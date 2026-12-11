use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use df::tract::{DfParams, DfTract, RuntimeParams};
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use ndarray::{ArrayView2, ArrayViewMut2};
use nnnoiseless::DenoiseState;

const RNNOISE_WET: f32 = 0.82;
const RNNOISE_DRY: f32 = 0.18;
const NO_ATTENUATION_LIMIT: f32 = 100.0;
const INT16_SCALE: f32 = 32768.0;
const MEASURE_WINDOW_FRAMES: u32 = 100;
const OVERLOAD_AVERAGE_MS: f64 = 5.0;
const OVERLOAD_SLOW_WINDOWS: u32 = 2;
const OVERLOAD_RECENT_WINDOWS: usize = 5;
const FAILED_TO_START: &str = "failed to start";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseQuality {
    #[default]
    Standard,
    High,
}

pub type NoiseFallback = Arc<dyn Fn(String) + Send + Sync>;

fn resample(input: &[f32], output_len: usize) -> Vec<f32> {
    if input.is_empty() || output_len == 0 {
        return vec![0.0; output_len];
    }
    if input.len() == output_len {
        return input.to_vec();
    }
    let scale = (input.len() - 1) as f32 / (output_len.max(2) - 1) as f32;
    (0..output_len)
        .map(|index| {
            let position = index as f32 * scale;
            let lower = position.floor() as usize;
            let upper = (lower + 1).min(input.len() - 1);
            let fraction = position - lower as f32;
            input[lower] + (input[upper] - input[lower]) * fraction
        })
        .collect()
}

pub struct RnnoiseProcessor {
    state: Box<DenoiseState<'static>>,
    denoised: Vec<f32>,
}

impl Default for RnnoiseProcessor {
    fn default() -> Self {
        Self {
            state: DenoiseState::new(),
            denoised: vec![0.0; DenoiseState::FRAME_SIZE],
        }
    }
}

impl RnnoiseProcessor {
    pub fn process(&mut self, samples: &mut [f32]) {
        if samples.is_empty() {
            return;
        }
        let frame = resample(samples, DenoiseState::FRAME_SIZE);
        self.state.process_frame(&mut self.denoised, &frame);
        let denoised = resample(&self.denoised, samples.len());
        for (sample, clean) in samples.iter_mut().zip(denoised) {
            *sample = clean * RNNOISE_WET + *sample * RNNOISE_DRY;
        }
    }
}

#[derive(Default)]
struct OverloadMeter {
    window_frames: u32,
    window_ms: f64,
    windows_measured: usize,
    recent_slow: [bool; OVERLOAD_RECENT_WINDOWS],
    slow_windows: u32,
}

impl OverloadMeter {
    fn record(&mut self, elapsed_ms: f64) -> Option<f64> {
        self.window_ms += elapsed_ms;
        self.window_frames += 1;
        if self.window_frames < MEASURE_WINDOW_FRAMES {
            return None;
        }
        let average_ms = self.window_ms / f64::from(self.window_frames);
        self.window_ms = 0.0;
        self.window_frames = 0;
        self.windows_measured += 1;
        if self.windows_measured == 1 {
            return None;
        }
        let slot = self.windows_measured % OVERLOAD_RECENT_WINDOWS;
        let is_slow = average_ms > OVERLOAD_AVERAGE_MS;
        if self.recent_slow[slot] {
            self.slow_windows -= 1;
        }
        if is_slow {
            self.slow_windows += 1;
        }
        self.recent_slow[slot] = is_slow;
        (self.slow_windows >= OVERLOAD_SLOW_WINDOWS).then_some(average_ms)
    }
}

struct DeepFilterModel(DfTract);

unsafe impl Send for DeepFilterModel {}

pub struct DeepFilterProcessor {
    model: DeepFilterModel,
    noisy: Vec<f32>,
    enhanced: Vec<f32>,
    meter: OverloadMeter,
}

impl DeepFilterProcessor {
    pub fn new() -> Result<Self, String> {
        let params = RuntimeParams::default_with_ch(1).with_atten_lim(NO_ATTENUATION_LIMIT);
        let model =
            DfTract::new(DfParams::default(), &params).map_err(|error| error.to_string())?;
        let hop_size = model.hop_size;
        Ok(Self {
            model: DeepFilterModel(model),
            noisy: vec![0.0; hop_size],
            enhanced: vec![0.0; hop_size],
            meter: OverloadMeter::default(),
        })
    }

    pub fn process(&mut self, samples: &mut [f32]) -> Result<(), String> {
        if samples.is_empty() {
            return Ok(());
        }
        let hop_size = self.model.0.hop_size;
        let frame = resample(samples, hop_size);
        for (noisy, sample) in self.noisy.iter_mut().zip(frame) {
            *noisy = sample / INT16_SCALE;
        }
        let noisy = ArrayView2::from_shape((1, hop_size), &self.noisy)
            .map_err(|error| error.to_string())?;
        let enhanced = ArrayViewMut2::from_shape((1, hop_size), &mut self.enhanced)
            .map_err(|error| error.to_string())?;
        let started_at = Instant::now();
        self.model
            .0
            .process(noisy, enhanced)
            .map_err(|error| error.to_string())?;
        let elapsed_ms = started_at.elapsed().as_secs_f64() * 1000.0;
        if let Some(average_ms) = self.meter.record(elapsed_ms) {
            return Err(format!("too slow ({average_ms:.1} ms per frame)"));
        }
        let enhanced = resample(&self.enhanced, samples.len());
        for (sample, clean) in samples.iter_mut().zip(enhanced) {
            *sample = (clean * INT16_SCALE).clamp(-INT16_SCALE, INT16_SCALE - 1.0);
        }
        Ok(())
    }
}

pub struct NoiseProcessor {
    rnnoise: RnnoiseProcessor,
    deep_filter: Option<DeepFilterProcessor>,
    loading: Option<Receiver<Result<DeepFilterProcessor, String>>>,
    on_fallback: Option<NoiseFallback>,
}

impl NoiseProcessor {
    pub fn new(quality: NoiseQuality, on_fallback: Option<NoiseFallback>) -> Self {
        let loading = (quality == NoiseQuality::High).then(|| {
            let (sender, receiver) = mpsc::channel();
            let _ = std::thread::Builder::new()
                .name("mutualzz-deep-filter".to_owned())
                .spawn(move || {
                    let _ = sender.send(DeepFilterProcessor::new());
                });
            receiver
        });
        Self {
            rnnoise: RnnoiseProcessor::default(),
            deep_filter: None,
            loading,
            on_fallback,
        }
    }

    fn report_fallback(&self, reason: String) {
        if let Some(on_fallback) = &self.on_fallback {
            on_fallback(reason);
        }
    }

    fn poll_loading(&mut self) {
        let Some(loading) = &self.loading else {
            return;
        };
        match loading.try_recv() {
            Ok(Ok(processor)) => {
                self.deep_filter = Some(processor);
                self.loading = None;
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                self.loading = None;
                self.report_fallback(FAILED_TO_START.to_owned());
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    pub fn process(&mut self, samples: &mut [f32]) {
        self.poll_loading();
        if let Some(deep_filter) = &mut self.deep_filter {
            match deep_filter.process(samples) {
                Ok(()) => return,
                Err(reason) => {
                    self.deep_filter = None;
                    self.report_fallback(reason);
                }
            }
        }
        self.rnnoise.process(samples);
    }
}

pub fn apply_noise_suppression(
    factory: &PeerConnectionFactory,
    enabled: bool,
    quality: NoiseQuality,
    on_fallback: Option<NoiseFallback>,
) {
    if enabled {
        let mut processor = NoiseProcessor::new(quality, on_fallback);
        factory.set_capture_processor(Box::new(move |samples: &mut [f32], _sample_rate: i32| {
            processor.process(samples)
        }));
    }
    factory.set_capture_processing_enabled(enabled);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_endpoints_and_length() {
        let samples = [0.0, 10.0, 20.0];
        let up = resample(&samples, 5);
        assert_eq!(up, [0.0, 5.0, 10.0, 15.0, 20.0]);
        assert_eq!(resample(&up, 3), [0.0, 10.0, 20.0]);
        assert_eq!(resample(&[], 4), [0.0; 4]);
    }

    #[test]
    fn silence_stays_silent_and_frames_keep_their_size() {
        let mut processor = RnnoiseProcessor::default();
        let mut frame = vec![0.0; DenoiseState::FRAME_SIZE];
        processor.process(&mut frame);
        assert!(frame.iter().all(|sample| sample.abs() < 1.0));
        let mut short = vec![0.0; 160];
        processor.process(&mut short);
        assert_eq!(short.len(), 160);
    }

    #[test]
    fn overload_needs_two_slow_windows_after_the_first() {
        let mut meter = OverloadMeter::default();
        let mut reports = Vec::new();
        for window in 0..4 {
            for _ in 0..MEASURE_WINDOW_FRAMES {
                if let Some(average_ms) = meter.record(10.0) {
                    reports.push((window, average_ms));
                }
            }
        }
        assert_eq!(reports, [(2, 10.0), (3, 10.0)]);
        let mut fast = OverloadMeter::default();
        for _ in 0..MEASURE_WINDOW_FRAMES * 10 {
            assert_eq!(fast.record(1.0), None);
        }
    }

    #[test]
    fn deep_filter_keeps_frame_sizes_and_silence() {
        let mut processor = DeepFilterProcessor::new().expect("model loads");
        let mut frame = vec![0.0; 480];
        processor.process(&mut frame).expect("frame processes");
        assert!(frame.iter().all(|sample| sample.abs() < 1.0));
        let mut short = vec![0.0; 160];
        processor
            .process(&mut short)
            .expect("short frame processes");
        assert_eq!(short.len(), 160);
    }
}
