use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(not(windows))]
use libwebrtc::audio_source::native::NativeAudioSource;

#[cfg(not(windows))]
use crate::noise::{NoiseFallback, NoiseQuality};

pub const CAPTURE_SAMPLE_RATE: u32 = 48_000;
pub const CAPTURE_FRAME_SAMPLES: usize = (CAPTURE_SAMPLE_RATE / 100) as usize;

static CAPTURE_GAIN_BITS: AtomicU32 = AtomicU32::new(0x3f80_0000);

pub fn uses_own_capture() -> bool {
    cfg!(windows)
}

pub fn set_capture_gain(gain: f32) {
    CAPTURE_GAIN_BITS.store(gain.to_bits(), Ordering::Relaxed);
}

#[cfg(any(windows, test))]
fn capture_gain() -> f32 {
    f32::from_bits(CAPTURE_GAIN_BITS.load(Ordering::Relaxed))
}

pub fn downmix_to_mono(frame: &[f32]) -> f32 {
    if frame.is_empty() {
        return 0.0;
    }
    frame.iter().sum::<f32>() / frame.len() as f32
}

#[derive(Debug, Clone)]
pub struct CaptureError(pub String);

impl std::fmt::Display for CaptureError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CaptureError {}

#[cfg(windows)]
pub use own::{MicCapture, process_render};

#[cfg(not(windows))]
pub struct MicCapture {
    source: NativeAudioSource,
}

#[cfg(not(windows))]
impl MicCapture {
    pub fn start(
        _device_id: Option<&str>,
        _noise_suppression: bool,
        _quality: NoiseQuality,
        _on_fallback: Option<NoiseFallback>,
    ) -> Result<Self, CaptureError> {
        Err(CaptureError("own capture is Windows only".to_owned()))
    }

    pub fn source(&self) -> NativeAudioSource {
        self.source.clone()
    }
}

#[cfg(not(windows))]
pub fn process_render(_frame: &[i16], _sample_rate: u32, _channels: u32) {}

#[cfg(windows)]
mod own {
    use std::borrow::Cow;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, Weak, mpsc as std_mpsc};
    use std::thread::JoinHandle;
    use std::time::Duration;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, Sample, SampleFormat, SizedSample};
    use libwebrtc::audio_frame::AudioFrame;
    use libwebrtc::audio_source::AudioSourceOptions;
    use libwebrtc::audio_source::native::NativeAudioSource;
    use libwebrtc::native::apm::AudioProcessingModule;
    use tokio::sync::mpsc;
    use tokio::task::JoinHandle as TaskHandle;

    use super::{
        CAPTURE_FRAME_SAMPLES, CAPTURE_SAMPLE_RATE, CaptureError, capture_gain, downmix_to_mono,
    };
    use crate::noise::{NoiseFallback, NoiseProcessor, NoiseQuality};
    use crate::playout::StereoResampler;

    const QUEUE_SIZE_MS: u32 = 100;
    const STREAM_DELAY_MS: i32 = 40;
    const STOP_POLL: Duration = Duration::from_millis(50);

    type SharedProcessing = Arc<Mutex<AudioProcessingModule>>;

    static PROCESSING: Mutex<Vec<Weak<Mutex<AudioProcessingModule>>>> = Mutex::new(Vec::new());

    fn register_processing(webrtc_noise_suppression: bool) -> SharedProcessing {
        let processing = Arc::new(Mutex::new(AudioProcessingModule::new(
            true,
            true,
            true,
            webrtc_noise_suppression,
        )));
        let mut registered = PROCESSING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        registered.retain(|entry| entry.strong_count() > 0);
        registered.push(Arc::downgrade(&processing));
        processing
    }

    pub fn process_render(frame: &[i16], sample_rate: u32, channels: u32) {
        let live: Vec<SharedProcessing> = PROCESSING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        for processing in live {
            let mut reference = frame.to_vec();
            if let Ok(mut processing) = processing.lock() {
                let _ = processing.process_reverse_stream(
                    &mut reference,
                    sample_rate as i32,
                    channels as i32,
                );
            }
        }
    }

    pub struct MicCapture {
        source: NativeAudioSource,
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
        pump: TaskHandle<()>,
    }

    impl MicCapture {
        pub fn start(
            device_id: Option<&str>,
            noise_suppression: bool,
            quality: NoiseQuality,
            on_fallback: Option<NoiseFallback>,
        ) -> Result<Self, CaptureError> {
            let source = NativeAudioSource::new(
                AudioSourceOptions {
                    echo_cancellation: false,
                    noise_suppression: false,
                    auto_gain_control: false,
                },
                CAPTURE_SAMPLE_RATE,
                1,
                QUEUE_SIZE_MS,
            );
            let processing = register_processing(!noise_suppression);
            let (sender, receiver) = mpsc::unbounded_channel::<(u32, Vec<f32>)>();
            let pump = tokio::spawn(run_pump(
                source.clone(),
                processing,
                noise_suppression.then(|| NoiseProcessor::new(quality, on_fallback)),
                receiver,
            ));
            let stop = Arc::new(AtomicBool::new(false));
            let (opened_sender, opened) = std_mpsc::channel::<Result<(), CaptureError>>();
            let thread_stop = stop.clone();
            let device_id = device_id.map(str::to_owned);
            let thread = std::thread::Builder::new()
                .name("mutualzz-capture".to_owned())
                .spawn(move || {
                    let stream = match open_stream(device_id.as_deref(), sender) {
                        Ok(stream) => stream,
                        Err(error) => {
                            let _ = opened_sender.send(Err(error));
                            return;
                        }
                    };
                    let _ = opened_sender.send(Ok(()));
                    while !thread_stop.load(Ordering::Relaxed) {
                        std::thread::sleep(STOP_POLL);
                    }
                    drop(stream);
                })
                .map_err(|error| CaptureError(error.to_string()))?;
            match opened.recv() {
                Ok(Ok(())) => Ok(Self {
                    source,
                    stop,
                    thread: Some(thread),
                    pump,
                }),
                Ok(Err(error)) => {
                    pump.abort();
                    let _ = thread.join();
                    Err(error)
                }
                Err(_) => {
                    pump.abort();
                    let _ = thread.join();
                    Err(CaptureError("capture thread ended".to_owned()))
                }
            }
        }

        pub fn source(&self) -> NativeAudioSource {
            self.source.clone()
        }
    }

    impl Drop for MicCapture {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            self.pump.abort();
        }
    }

    fn find_input(host: &cpal::Host, device_id: Option<&str>) -> Option<cpal::Device> {
        if let Some(device_id) = device_id {
            let found = host.input_devices().ok()?.find(|device| {
                device
                    .id()
                    .is_ok_and(|candidate| candidate.id() == device_id)
            });
            if found.is_some() {
                return found;
            }
        }
        host.default_input_device()
    }

    fn open_stream(
        device_id: Option<&str>,
        sender: mpsc::UnboundedSender<(u32, Vec<f32>)>,
    ) -> Result<cpal::Stream, CaptureError> {
        let host = cpal::default_host();
        let device = find_input(&host, device_id)
            .ok_or_else(|| CaptureError("no input device".to_owned()))?;
        let supported = device
            .default_input_config()
            .map_err(|error| CaptureError(error.to_string()))?;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let stream = match sample_format {
            SampleFormat::F32 => build_stream::<f32>(&device, &config, sender),
            SampleFormat::I16 => build_stream::<i16>(&device, &config, sender),
            SampleFormat::I32 => build_stream::<i32>(&device, &config, sender),
            SampleFormat::U16 => build_stream::<u16>(&device, &config, sender),
            other => {
                return Err(CaptureError(format!("unsupported sample format {other}")));
            }
        }?;
        stream
            .play()
            .map_err(|error| CaptureError(error.to_string()))?;
        Ok(stream)
    }

    fn build_stream<T: SizedSample + Send + 'static>(
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        sender: mpsc::UnboundedSender<(u32, Vec<f32>)>,
    ) -> Result<cpal::Stream, CaptureError>
    where
        f32: FromSample<T>,
    {
        let channels = usize::from(config.channels).max(1);
        let sample_rate = config.sample_rate;
        device
            .build_input_stream::<T, _, _>(
                *config,
                move |data: &[T], _info: &cpal::InputCallbackInfo| {
                    let mut frame = vec![0.0f32; channels];
                    let mono: Vec<f32> = data
                        .chunks_exact(channels)
                        .map(|samples| {
                            for (slot, sample) in frame.iter_mut().zip(samples) {
                                *slot = sample.to_sample::<f32>();
                            }
                            downmix_to_mono(&frame)
                        })
                        .collect();
                    let _ = sender.send((sample_rate, mono));
                },
                |error| eprintln!("voice capture error: {error}"),
                None,
            )
            .map_err(|error| CaptureError(error.to_string()))
    }

    async fn run_pump(
        source: NativeAudioSource,
        processing: SharedProcessing,
        mut noise: Option<NoiseProcessor>,
        mut receiver: mpsc::UnboundedReceiver<(u32, Vec<f32>)>,
    ) {
        let mut resampler: Option<(u32, StereoResampler)> = None;
        let mut resampled: Vec<[f32; 2]> = Vec::new();
        let mut pending: Vec<f32> = Vec::new();
        while let Some((sample_rate, mono)) = receiver.recv().await {
            let resampler = match &mut resampler {
                Some((rate, resampler)) if *rate == sample_rate => resampler,
                slot => {
                    *slot = Some((
                        sample_rate,
                        StereoResampler::new(sample_rate, CAPTURE_SAMPLE_RATE),
                    ));
                    &mut slot.as_mut().expect("resampler just set").1
                }
            };
            let stereo: Vec<[f32; 2]> = mono.iter().map(|sample| [*sample, *sample]).collect();
            resampled.clear();
            resampler.process(&stereo, &mut resampled);
            pending.extend(resampled.iter().map(|[left, _right]| *left));
            while pending.len() >= CAPTURE_FRAME_SAMPLES {
                let chunk: Vec<f32> = pending.drain(..CAPTURE_FRAME_SAMPLES).collect();
                let frame = process_frame(&chunk, &processing, noise.as_mut());
                let _ = source
                    .capture_frame(&AudioFrame {
                        data: Cow::Owned(frame),
                        sample_rate: CAPTURE_SAMPLE_RATE,
                        num_channels: 1,
                        samples_per_channel: CAPTURE_FRAME_SAMPLES as u32,
                    })
                    .await;
            }
        }
    }

    fn process_frame(
        chunk: &[f32],
        processing: &SharedProcessing,
        noise: Option<&mut NoiseProcessor>,
    ) -> Vec<i16> {
        let mut frame: Vec<i16> = chunk
            .iter()
            .map(|sample| sample.to_sample::<i16>())
            .collect();
        if let Ok(mut processing) = processing.lock() {
            let _ = processing.set_stream_delay_ms(STREAM_DELAY_MS);
            let _ = processing.process_stream(&mut frame, CAPTURE_SAMPLE_RATE as i32, 1);
        }
        let mut samples: Vec<f32> = frame.iter().map(|sample| f32::from(*sample)).collect();
        if let Some(noise) = noise {
            noise.process(&mut samples);
        }
        let gain = capture_gain();
        samples
            .iter()
            .map(|sample| (sample * gain).clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_averages_channels() {
        assert_eq!(downmix_to_mono(&[0.5, -0.5]), 0.0);
        assert_eq!(downmix_to_mono(&[0.2, 0.4, 0.6, 0.8]), 0.5);
        assert_eq!(downmix_to_mono(&[]), 0.0);
    }

    #[test]
    fn capture_gain_round_trips() {
        set_capture_gain(1.5);
        assert_eq!(capture_gain(), 1.5);
        set_capture_gain(1.0);
    }
}
