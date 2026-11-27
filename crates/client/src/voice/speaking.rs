pub const SPEAKING_ON_DELAY_MS: i64 = 50;
pub const SPEAKING_OFF_DELAY_MS: i64 = 250;
pub const SPEAKING_TICK_MS: u64 = 75;
pub const AUTO_SPEAKING_THRESHOLD: f32 = 0.05;
const MIN_SPEAKING_THRESHOLD: f32 = 0.01;
const SPEAKING_THRESHOLD_RANGE: f32 = 0.14;
const MAX_SENSITIVITY: f32 = 100.0;

pub fn sensitivity_to_threshold(sensitivity: f32, auto: bool) -> f32 {
    if auto {
        return AUTO_SPEAKING_THRESHOLD;
    }
    let clamped = sensitivity.clamp(0.0, MAX_SENSITIVITY);
    MIN_SPEAKING_THRESHOLD + (clamped / MAX_SENSITIVITY) * SPEAKING_THRESHOLD_RANGE
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeakingDetector {
    pub speaking: bool,
    last_above: i64,
    last_below: i64,
}

impl SpeakingDetector {
    pub fn update(&mut self, level: f32, threshold: f32, now: i64) -> Option<bool> {
        if level > threshold {
            self.last_above = now;
            if !self.speaking && now - self.last_below > SPEAKING_ON_DELAY_MS {
                self.speaking = true;
                return Some(true);
            }
        } else {
            self.last_below = now;
            if self.speaking && now - self.last_above > SPEAKING_OFF_DELAY_MS {
                self.speaking = false;
                return Some(false);
            }
        }
        None
    }

    pub fn reset(&mut self) -> bool {
        let was_speaking = self.speaking;
        self.speaking = false;
        was_speaking
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_follow_the_sensitivity_slider() {
        assert_eq!(
            sensitivity_to_threshold(35.0, true),
            AUTO_SPEAKING_THRESHOLD
        );
        assert!((sensitivity_to_threshold(0.0, false) - 0.01).abs() < f32::EPSILON);
        assert!((sensitivity_to_threshold(150.0, false) - 0.15).abs() < 1e-6);
    }

    #[test]
    fn speaking_turns_on_after_quiet_and_off_after_the_hold() {
        let mut detector = SpeakingDetector::default();
        assert_eq!(detector.update(0.0, 0.05, 0), None);
        assert_eq!(detector.update(0.2, 0.05, 40), None);
        assert_eq!(detector.update(0.2, 0.05, 75), Some(true));
        assert_eq!(detector.update(0.0, 0.05, 150), None);
        assert_eq!(detector.update(0.0, 0.05, 300), None);
        assert_eq!(detector.update(0.0, 0.05, 330), Some(false));
        assert!(!detector.reset());
    }
}
