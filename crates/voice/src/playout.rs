#[cfg(not(windows))]
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
#[cfg(not(windows))]
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;

#[cfg(windows)]
pub use external::{set_playout_device, set_playout_enabled};

#[cfg(not(windows))]
pub fn set_playout_enabled(factory: &PeerConnectionFactory, enabled: bool) {
    factory.set_adm_playout_enabled(enabled);
}

#[cfg(not(windows))]
pub fn set_playout_device(factory: &PeerConnectionFactory, device_id: Option<&str>) {
    let Some(device_id) = device_id else {
        return;
    };
    let enabled = factory.adm_playout_enabled();
    factory.set_adm_playout_enabled(false);
    factory.set_playout_device_by_guid(device_id);
    factory.set_adm_playout_enabled(enabled);
}

const PULL_SAMPLE_RATE_FALLBACK: u32 = 48_000;
const PULL_CHANNELS: usize = 2;

pub fn pull_sample_rate(device_sample_rate: u32) -> u32 {
    if device_sample_rate > 0 && device_sample_rate.is_multiple_of(100) {
        device_sample_rate
    } else {
        PULL_SAMPLE_RATE_FALLBACK
    }
}

pub fn map_stereo_frame(left: f32, right: f32, output: &mut [f32]) {
    match output.len() {
        0 => {}
        1 => output[0] = (left + right) * 0.5,
        _ => {
            output[0] = left;
            output[1] = right;
            for sample in &mut output[2..] {
                *sample = 0.0;
            }
        }
    }
}

pub struct StereoResampler {
    ratio: f64,
    position: f64,
    previous: [f32; 2],
}

impl StereoResampler {
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        Self {
            ratio: f64::from(input_rate) / f64::from(output_rate.max(1)),
            position: 0.0,
            previous: [0.0; 2],
        }
    }

    pub fn is_passthrough(&self) -> bool {
        (self.ratio - 1.0).abs() < f64::EPSILON
    }

    pub fn process(&mut self, input: &[[f32; 2]], output: &mut Vec<[f32; 2]>) {
        if self.is_passthrough() {
            output.extend_from_slice(input);
            return;
        }
        let input_len = input.len() as f64;
        while self.position < input_len {
            let index = self.position.floor();
            let fraction = (self.position - index) as f32;
            let index = index as usize;
            let current = if index == 0 {
                self.previous
            } else {
                input[index - 1]
            };
            let next = input[index];
            output.push([
                current[0] + (next[0] - current[0]) * fraction,
                current[1] + (next[1] - current[1]) * fraction,
            ]);
            self.position += self.ratio;
        }
        self.position -= input_len;
        if let Some(last) = input.last() {
            self.previous = *last;
        }
    }
}

#[cfg(windows)]
mod external {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::thread::JoinHandle;
    use std::time::Duration;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use libwebrtc::peer_connection_factory::PeerConnectionFactory;
    use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;

    use super::{PULL_CHANNELS, StereoResampler, map_stereo_frame, pull_sample_rate};

    const STOP_POLL: Duration = Duration::from_millis(50);

    #[derive(Default)]
    struct PlayoutController {
        enabled: bool,
        device_id: Option<String>,
        renderer: Option<Renderer>,
    }

    static CONTROLLER: Mutex<Option<PlayoutController>> = Mutex::new(None);

    fn with_controller<T>(callback: impl FnOnce(&mut PlayoutController) -> T) -> T {
        let mut slot = CONTROLLER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        callback(slot.get_or_insert_with(PlayoutController::default))
    }

    pub fn set_playout_enabled(factory: &PeerConnectionFactory, enabled: bool) {
        factory.set_external_playout(true);
        factory.set_adm_playout_enabled(enabled);
        with_controller(|controller| {
            controller.enabled = enabled;
            if !enabled {
                controller.renderer = None;
            } else if controller.renderer.is_none() {
                controller.renderer = Renderer::start(factory, controller.device_id.as_deref());
            }
        });
    }

    pub fn set_playout_device(factory: &PeerConnectionFactory, device_id: Option<&str>) {
        with_controller(|controller| {
            if controller.device_id.as_deref() == device_id && controller.renderer.is_some() {
                return;
            }
            controller.device_id = device_id.map(str::to_owned);
            if controller.enabled {
                controller.renderer = None;
                controller.renderer = Renderer::start(factory, device_id);
            }
        });
    }

    struct Renderer {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl Renderer {
        fn start(factory: &PeerConnectionFactory, device_id: Option<&str>) -> Option<Self> {
            let factory = factory.clone();
            let device_id = device_id.map(str::to_owned);
            let stop = Arc::new(AtomicBool::new(false));
            let (opened_sender, opened) = mpsc::channel::<bool>();
            let thread_stop = stop.clone();
            let thread = std::thread::Builder::new()
                .name("mutualzz-playout".to_owned())
                .spawn(move || {
                    let stream = match open_stream(factory, device_id.as_deref()) {
                        Ok(stream) => stream,
                        Err(error) => {
                            eprintln!("voice playout unavailable: {error}");
                            let _ = opened_sender.send(false);
                            return;
                        }
                    };
                    let _ = opened_sender.send(true);
                    while !thread_stop.load(Ordering::Relaxed) {
                        std::thread::sleep(STOP_POLL);
                    }
                    drop(stream);
                })
                .ok()?;
            if opened.recv().unwrap_or(false) {
                Some(Self {
                    stop,
                    thread: Some(thread),
                })
            } else {
                let _ = thread.join();
                None
            }
        }
    }

    impl Drop for Renderer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn find_device(host: &cpal::Host, device_id: Option<&str>) -> Option<cpal::Device> {
        if let Some(device_id) = device_id {
            let found = host.output_devices().ok()?.find(|device| {
                device
                    .id()
                    .is_ok_and(|candidate| candidate.id() == device_id)
            });
            if found.is_some() {
                return found;
            }
        }
        host.default_output_device()
    }

    fn open_stream(
        factory: PeerConnectionFactory,
        device_id: Option<&str>,
    ) -> Result<cpal::Stream, String> {
        let host = cpal::default_host();
        let device = find_device(&host, device_id).ok_or("no output device")?;
        let supported = device
            .default_output_config()
            .map_err(|error| error.to_string())?;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let stream = match sample_format {
            SampleFormat::F32 => build_stream::<f32>(&device, &config, factory),
            SampleFormat::I16 => build_stream::<i16>(&device, &config, factory),
            SampleFormat::I32 => build_stream::<i32>(&device, &config, factory),
            SampleFormat::U16 => build_stream::<u16>(&device, &config, factory),
            other => return Err(format!("unsupported sample format {other}")),
        }?;
        stream.play().map_err(|error| error.to_string())?;
        Ok(stream)
    }

    struct PullState {
        factory: PeerConnectionFactory,
        pull_rate: u32,
        device_channels: usize,
        pulled: Vec<i16>,
        stereo: Vec<[f32; 2]>,
        resampled: Vec<[f32; 2]>,
        resampler: StereoResampler,
        queue: VecDeque<f32>,
    }

    impl PullState {
        fn new(factory: PeerConnectionFactory, device_rate: u32, device_channels: usize) -> Self {
            let pull_rate = pull_sample_rate(device_rate);
            Self {
                factory,
                pull_rate,
                device_channels,
                pulled: vec![0; (pull_rate / 100) as usize * PULL_CHANNELS],
                stereo: Vec::new(),
                resampled: Vec::new(),
                resampler: StereoResampler::new(pull_rate, device_rate),
                queue: VecDeque::new(),
            }
        }

        fn pull_chunk(&mut self) {
            let filled = self.factory.pull_playout_audio(
                &mut self.pulled,
                self.pull_rate,
                PULL_CHANNELS as u32,
            );
            if !filled {
                self.pulled.fill(0);
            }
            self.stereo.clear();
            self.stereo
                .extend(
                    self.pulled
                        .as_chunks::<PULL_CHANNELS>()
                        .0
                        .iter()
                        .map(|[left, right]| {
                            [
                                f32::from(*left) / f32::from(i16::MAX),
                                f32::from(*right) / f32::from(i16::MAX),
                            ]
                        }),
                );
            self.resampled.clear();
            self.resampler.process(&self.stereo, &mut self.resampled);
            let mut device_frame = vec![0.0f32; self.device_channels];
            for [left, right] in &self.resampled {
                map_stereo_frame(*left, *right, &mut device_frame);
                self.queue.extend(device_frame.iter().copied());
            }
        }

        fn fill<T: SizedSample + FromSample<f32>>(&mut self, output: &mut [T]) {
            while self.queue.len() < output.len() {
                self.pull_chunk();
            }
            for sample in output.iter_mut() {
                let value = self.queue.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0);
                *sample = T::from_sample(value);
            }
        }
    }

    fn build_stream<T: SizedSample + FromSample<f32> + Send + 'static>(
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        factory: PeerConnectionFactory,
    ) -> Result<cpal::Stream, String> {
        let mut state = PullState::new(factory, config.sample_rate, config.channels as usize);
        device
            .build_output_stream::<T, _, _>(
                *config,
                move |output: &mut [T], _info: &cpal::OutputCallbackInfo| state.fill(output),
                |error| eprintln!("voice playout error: {error}"),
                None,
            )
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_rate_uses_ten_millisecond_friendly_device_rates() {
        assert_eq!(pull_sample_rate(96_000), 96_000);
        assert_eq!(pull_sample_rate(44_100), 44_100);
        assert_eq!(pull_sample_rate(22_050), 48_000);
        assert_eq!(pull_sample_rate(0), 48_000);
    }

    #[test]
    fn stereo_maps_to_front_pair_and_mono_downmixes() {
        let mut surround = [9.0; 8];
        map_stereo_frame(0.5, -0.5, &mut surround);
        assert_eq!(surround, [0.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let mut mono = [9.0];
        map_stereo_frame(0.5, 0.25, &mut mono);
        assert_eq!(mono, [0.375]);
    }

    #[test]
    fn resampler_keeps_the_rate_ratio_across_chunks() {
        let mut resampler = StereoResampler::new(48_000, 22_050);
        let input = vec![[0.25, -0.25]; 480];
        let mut output = Vec::new();
        for _ in 0..100 {
            resampler.process(&input, &mut output);
        }
        assert!(
            (output.len() as i64 - 22_050).abs() <= 1,
            "{}",
            output.len()
        );
        assert!(output[10..].iter().all(|frame| *frame == [0.25, -0.25]));
        let mut passthrough = StereoResampler::new(48_000, 48_000);
        let mut copied = Vec::new();
        passthrough.process(&input, &mut copied);
        assert_eq!(copied.len(), 480);
    }
}
