use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use futures_util::StreamExt;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, OfferOptions, PeerConnection};
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::peer_connection_factory::{PeerConnectionFactory, RtcConfiguration};
use tokio::task::JoinHandle;

use crate::devices::PlatformAudio;

const MIC_TEST_STREAM_ID: &str = "mic-test";
const MIC_TEST_TRACK_LABEL: &str = "mic-test";
const LEVEL_SAMPLE_RATE: i32 = 48_000;
const LEVEL_CHANNELS: i32 = 1;
const SAMPLE_SCALE: f32 = 32768.0;
const LEVEL_GAIN: f32 = 4.0;
const LEVEL_DECAY: f32 = 0.9;

#[derive(Debug)]
pub struct MicTestError(pub String);

impl std::fmt::Display for MicTestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for MicTestError {}

fn error(context: &str, cause: impl std::fmt::Display) -> MicTestError {
    MicTestError(format!("{context}: {cause}"))
}

pub fn meter_level(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples
        .iter()
        .map(|sample| {
            let normalized = f32::from(*sample) / SAMPLE_SCALE;
            normalized * normalized
        })
        .sum();
    ((sum / samples.len() as f32).sqrt() * LEVEL_GAIN).min(1.0)
}

pub fn smooth_level(previous: f32, target: f32) -> f32 {
    if target > previous {
        target
    } else {
        previous * LEVEL_DECAY + target * (1.0 - LEVEL_DECAY)
    }
}

#[derive(Clone, Default)]
pub struct MicTestLevel(Arc<AtomicU32>);

impl MicTestLevel {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, level: f32) {
        self.0.store(level.to_bits(), Ordering::Relaxed);
    }
}

pub struct MicTestOptions {
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub keep_recording: bool,
    pub keep_playout: bool,
    pub level: MicTestLevel,
    pub noise_suppression: bool,
    pub noise_suppression_quality: crate::noise::NoiseQuality,
    pub on_noise_fallback: Option<crate::noise::NoiseFallback>,
}

pub struct MicTest {
    factory: PeerConnectionFactory,
    _audio: Option<PlatformAudio>,
    sender: PeerConnection,
    receiver: PeerConnection,
    level_task: Arc<std::sync::Mutex<Option<JoinHandle<()>>>>,
    level: MicTestLevel,
    stopped: Arc<AtomicBool>,
    keep_recording: bool,
    keep_playout: bool,
    capture: Option<crate::capture::MicCapture>,
}

impl MicTest {
    pub async fn start(
        factory: PeerConnectionFactory,
        options: MicTestOptions,
    ) -> Result<Self, MicTestError> {
        let audio = PlatformAudio::acquire(&factory);
        let capture = if crate::capture::uses_own_capture() {
            Some(
                crate::capture::MicCapture::start(
                    options.input_device_id.as_deref(),
                    options.noise_suppression,
                    options.noise_suppression_quality,
                    options.on_noise_fallback.clone(),
                )
                .map_err(|cause| error("capture", cause))?,
            )
        } else {
            crate::select_input_device(&factory, options.input_device_id.as_deref());
            factory.set_adm_recording_enabled(true);
            None
        };
        if let Some(output_device_id) = options.output_device_id.as_deref() {
            crate::playout::set_playout_device(&factory, Some(output_device_id));
        }
        crate::playout::set_playout_enabled(&factory, true);

        let sender = factory
            .create_peer_connection(RtcConfiguration::default())
            .map_err(|cause| error("sender", cause))?;
        let receiver = factory
            .create_peer_connection(RtcConfiguration::default())
            .map_err(|cause| error("receiver", cause))?;
        let test = Self {
            factory: factory.clone(),
            _audio: audio,
            sender,
            receiver,
            level_task: Arc::new(std::sync::Mutex::new(None)),
            level: options.level.clone(),
            stopped: Arc::new(AtomicBool::new(false)),
            keep_recording: options.keep_recording,
            keep_playout: options.keep_playout,
            capture,
        };
        if test.capture.is_none() {
            crate::noise::apply_noise_suppression(
                &factory,
                options.noise_suppression,
                options.noise_suppression_quality,
                options.on_noise_fallback.clone(),
            );
        }
        test.connect(&factory, options.noise_suppression).await?;
        Ok(test)
    }

    async fn connect(
        &self,
        factory: &PeerConnectionFactory,
        noise_suppression: bool,
    ) -> Result<(), MicTestError> {
        let runtime = tokio::runtime::Handle::current();
        let receiver_runtime = runtime.clone();
        let track_runtime = runtime.clone();
        let to_receiver = self.receiver.clone();
        self.sender
            .on_ice_candidate(Some(Box::new(move |candidate| {
                let receiver = to_receiver.clone();
                runtime.spawn(async move {
                    let _ = receiver.add_ice_candidate(candidate).await;
                });
            })));
        let to_sender = self.sender.clone();
        self.receiver
            .on_ice_candidate(Some(Box::new(move |candidate| {
                let sender = to_sender.clone();
                receiver_runtime.spawn(async move {
                    let _ = sender.add_ice_candidate(candidate).await;
                });
            })));
        let level = self.level.clone();
        let stopped = self.stopped.clone();
        let level_task = self.level_task.clone();
        self.receiver.on_track(Some(Box::new(move |event| {
            let MediaStreamTrack::Audio(track) = event.track else {
                return;
            };
            let level = level.clone();
            let stopped = stopped.clone();
            let task = track_runtime.spawn(async move {
                let mut stream = NativeAudioStream::new(track, LEVEL_SAMPLE_RATE, LEVEL_CHANNELS);
                while let Some(frame) = stream.next().await {
                    if stopped.load(Ordering::Relaxed) {
                        return;
                    }
                    level.set(meter_level(&frame.data));
                }
            });
            if let Ok(mut slot) = level_task.lock()
                && let Some(previous) = slot.replace(task)
            {
                previous.abort();
            }
        })));

        let track = match &self.capture {
            Some(capture) => MediaStreamTrack::Audio(
                factory.create_audio_track(MIC_TEST_TRACK_LABEL, capture.source()),
            ),
            None => {
                MediaStreamTrack::Audio(factory.create_device_audio_track_with_noise_suppression(
                    MIC_TEST_TRACK_LABEL,
                    !noise_suppression,
                ))
            }
        };
        self.sender
            .add_track(track, &[MIC_TEST_STREAM_ID])
            .map_err(|cause| error("add track", cause))?;
        let offer = self
            .sender
            .create_offer(OfferOptions {
                ice_restart: false,
                offer_to_receive_audio: None,
                offer_to_receive_video: None,
            })
            .await
            .map_err(|cause| error("offer", cause))?;
        self.sender
            .set_local_description(offer.clone())
            .await
            .map_err(|cause| error("sender local", cause))?;
        self.receiver
            .set_remote_description(offer)
            .await
            .map_err(|cause| error("receiver remote", cause))?;
        let answer = self
            .receiver
            .create_answer(AnswerOptions::default())
            .await
            .map_err(|cause| error("answer", cause))?;
        self.receiver
            .set_local_description(answer.clone())
            .await
            .map_err(|cause| error("receiver local", cause))?;
        self.sender
            .set_remote_description(answer)
            .await
            .map_err(|cause| error("sender remote", cause))?;
        Ok(())
    }

    pub fn level(&self) -> MicTestLevel {
        self.level.clone()
    }

    pub fn stop(self) {
        drop(self);
    }
}

impl Drop for MicTest {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        if let Ok(mut slot) = self.level_task.lock()
            && let Some(task) = slot.take()
        {
            task.abort();
        }
        self.sender.on_ice_candidate(None);
        self.receiver.on_ice_candidate(None);
        self.receiver.on_track(None);
        self.sender.close();
        self.receiver.close();
        if self.capture.take().is_none() {
            self.factory.set_adm_recording_enabled(self.keep_recording);
        }
        crate::playout::set_playout_enabled(&self.factory, self.keep_playout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_matches_electron_scale_and_decay() {
        assert_eq!(meter_level(&[]), 0.0);
        assert_eq!(meter_level(&[i16::MAX; 8]), 1.0);
        let quiet = meter_level(&[2048; 8]);
        assert!((quiet - 0.25).abs() < 0.001, "{quiet}");
        assert_eq!(smooth_level(0.2, 0.6), 0.6);
        let decayed = smooth_level(1.0, 0.0);
        assert!((decayed - 0.9).abs() < 0.0001, "{decayed}");
    }
}
