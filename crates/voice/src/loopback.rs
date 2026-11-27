use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_source::native::NativeAudioSource;
use tokio::sync::mpsc;
use tokio::task::JoinHandle as TaskHandle;

const FRAMES_PER_SECOND: u32 = 100;
const QUEUE_SIZE_MS: u32 = 1000;
const STOP_POLL: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub struct LoopbackError(pub String);

impl std::fmt::Display for LoopbackError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for LoopbackError {}

pub fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

pub struct SampleChunker {
    samples_per_frame: usize,
    pending: Vec<i16>,
}

impl SampleChunker {
    pub fn new(sample_rate: u32, channels: u32) -> Self {
        Self {
            samples_per_frame: (sample_rate / FRAMES_PER_SECOND * channels) as usize,
            pending: Vec::new(),
        }
    }

    pub fn push(&mut self, samples: &[i16]) -> Vec<Vec<i16>> {
        self.pending.extend_from_slice(samples);
        let mut frames = Vec::new();
        while self.samples_per_frame > 0 && self.pending.len() >= self.samples_per_frame {
            let rest = self.pending.split_off(self.samples_per_frame);
            frames.push(std::mem::replace(&mut self.pending, rest));
        }
        frames
    }
}

pub struct LoopbackAudio {
    source: NativeAudioSource,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pump: TaskHandle<()>,
}

impl LoopbackAudio {
    pub fn start() -> Result<Self, LoopbackError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| LoopbackError("no output device".to_owned()))?;
        let supported = device
            .default_output_config()
            .map_err(|error| LoopbackError(error.to_string()))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate;
        let channels = u32::from(config.channels);
        let source = NativeAudioSource::new(
            AudioSourceOptions {
                echo_cancellation: false,
                noise_suppression: false,
                auto_gain_control: false,
            },
            sample_rate,
            channels,
            QUEUE_SIZE_MS,
        );
        let (sender, mut receiver) = mpsc::unbounded_channel::<Vec<i16>>();
        let pump = {
            let source = source.clone();
            tokio::spawn(async move {
                let mut chunker = SampleChunker::new(sample_rate, channels);
                while let Some(samples) = receiver.recv().await {
                    for frame in chunker.push(&samples) {
                        let samples_per_channel = frame.len() as u32 / channels;
                        let _ = source
                            .capture_frame(&AudioFrame {
                                data: Cow::Owned(frame),
                                sample_rate,
                                num_channels: channels,
                                samples_per_channel,
                            })
                            .await;
                    }
                }
            })
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (opened_sender, opened) = std::sync::mpsc::channel::<Result<(), LoopbackError>>();
        let thread = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("mutualzz-loopback".to_owned())
                .spawn(move || {
                    let error_callback = |error| eprintln!("loopback audio error: {error}");
                    let stream = match sample_format {
                        SampleFormat::F32 => {
                            let sender = sender.clone();
                            device.build_input_stream::<f32, _, _>(
                                config,
                                move |data, _info| {
                                    let _ =
                                        sender.send(data.iter().copied().map(f32_to_i16).collect());
                                },
                                error_callback,
                                None,
                            )
                        }
                        SampleFormat::I16 => {
                            let sender = sender.clone();
                            device.build_input_stream::<i16, _, _>(
                                config,
                                move |data, _info| {
                                    let _ = sender.send(data.to_vec());
                                },
                                error_callback,
                                None,
                            )
                        }
                        other => {
                            let _ = opened_sender.send(Err(LoopbackError(format!(
                                "unsupported sample format {other}"
                            ))));
                            return;
                        }
                    };
                    let stream = match stream.and_then(|stream| stream.play().map(|()| stream)) {
                        Ok(stream) => stream,
                        Err(error) => {
                            let _ = opened_sender.send(Err(LoopbackError(error.to_string())));
                            return;
                        }
                    };
                    let _ = opened_sender.send(Ok(()));
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(STOP_POLL);
                    }
                    drop(stream);
                })
                .map_err(|error| LoopbackError(error.to_string()))?
        };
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
                Err(LoopbackError("loopback thread ended".to_owned()))
            }
        }
    }

    pub fn source(&self) -> NativeAudioSource {
        self.source.clone()
    }
}

impl Drop for LoopbackAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.pump.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunker_emits_ten_millisecond_frames() {
        let mut chunker = SampleChunker::new(48_000, 2);
        assert!(chunker.push(&[0; 500]).is_empty());
        let frames = chunker.push(&[0; 1000]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].len(), 960);
        assert_eq!(chunker.push(&[0; 420]).len(), 1);
    }

    #[test]
    fn samples_convert_and_clamp() {
        assert_eq!(f32_to_i16(0.0), 0);
        assert_eq!(f32_to_i16(1.5), i16::MAX);
        assert_eq!(f32_to_i16(-1.0), -i16::MAX);
    }
}
