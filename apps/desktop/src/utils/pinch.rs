use gpui::{PinchEvent, TouchPhase};

const WHEEL_PIXELS_PER_LOG_SCALE: f64 = 100.0;
const REPORTS_RELATIVE_SCALE: bool = cfg!(any(windows, target_os = "macos"));

pub struct PinchWheel {
    scale: f64,
}

impl Default for PinchWheel {
    fn default() -> Self {
        Self { scale: 1.0 }
    }
}

impl PinchWheel {
    pub fn wheel_pixels(&mut self, event: &PinchEvent) -> f64 {
        if event.phase == TouchPhase::Started {
            self.scale = 1.0;
        }
        self.advance(f64::from(event.delta), REPORTS_RELATIVE_SCALE)
    }

    fn advance(&mut self, delta: f64, is_relative: bool) -> f64 {
        let step = if is_relative {
            1.0 + delta
        } else {
            (self.scale + delta) / self.scale
        };
        if !step.is_finite() || step <= 0.0 {
            return 0.0;
        }
        self.scale *= step;
        WHEEL_PIXELS_PER_LOG_SCALE * step.ln()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close_to(value: f64, expected: f64) -> bool {
        (value - expected).abs() < 1e-4
    }

    #[test]
    fn absolute_scales_add_up_to_the_whole_pinch() {
        let mut pinch = PinchWheel::default();
        let total: f64 = [0.25, 0.25, 0.5]
            .into_iter()
            .map(|delta| pinch.advance(delta, false))
            .sum();
        assert!(close_to(total, 100.0 * 2.0_f64.ln()));
    }

    #[test]
    fn relative_scales_add_up_to_the_whole_pinch() {
        let mut pinch = PinchWheel::default();
        let total: f64 = [1.0, 1.0]
            .into_iter()
            .map(|delta| pinch.advance(delta, true))
            .sum();
        assert!(close_to(total, 100.0 * 4.0_f64.ln()));
    }

    #[test]
    fn pinching_out_and_back_cancels_out() {
        let mut pinch = PinchWheel::default();
        let total = pinch.advance(0.5, false) + pinch.advance(-0.5, false);
        assert!(close_to(total, 0.0));
    }

    #[test]
    fn impossible_scales_are_ignored() {
        let mut pinch = PinchWheel::default();
        assert_eq!(pinch.advance(-1.0, false), 0.0);
        assert_eq!(pinch.advance(-2.0, true), 0.0);
    }

    #[test]
    fn a_new_pinch_starts_at_the_natural_scale() {
        let mut pinch = PinchWheel::default();
        pinch.advance(1.0, false);
        let started = PinchEvent {
            phase: TouchPhase::Started,
            ..PinchEvent::default()
        };
        assert_eq!(pinch.wheel_pixels(&started), 0.0);
        assert_eq!(pinch.scale, 1.0);
    }
}
