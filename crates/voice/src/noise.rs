use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use nnnoiseless::DenoiseState;

const RNNOISE_WET: f32 = 0.82;
const RNNOISE_DRY: f32 = 0.18;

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

pub fn install_rnnoise(factory: &PeerConnectionFactory) {
    let mut processor = RnnoiseProcessor::default();
    factory.set_capture_processor(Box::new(move |samples: &mut [f32], _sample_rate: i32| {
        processor.process(samples)
    }));
}

pub fn set_rnnoise_enabled(factory: &PeerConnectionFactory, enabled: bool) {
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
}
