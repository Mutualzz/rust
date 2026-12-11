pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    let sample = |a: f32, b: f32, t: f32| {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * a + 3.0 * inverse * t * t * b + t * t * t
    };
    let mut lower = 0.0_f32;
    let mut upper = 1.0_f32;
    let mut t = progress;
    for _ in 0..24 {
        let x = sample(x1, x2, t);
        if (x - progress).abs() < 1e-5 {
            break;
        }
        if x < progress {
            lower = t;
        } else {
            upper = t;
        }
        t = (lower + upper) / 2.0;
    }
    sample(y1, y2, t)
}

pub fn ease_in_out(progress: f32) -> f32 {
    cubic_bezier(0.42, 0.0, 0.58, 1.0, progress)
}

pub fn cycle_progress(time_ms: f64, duration_ms: f64, delay_ms: f64) -> f32 {
    if duration_ms <= 0.0 {
        return 0.0;
    }
    ((time_ms - delay_ms).rem_euclid(duration_ms) / duration_ms) as f32
}

fn eased_segment(progress: f32, start: f32, end: f32, from: f32, to: f32) -> f32 {
    let local = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    from + (to - from) * ease_in_out(local)
}

pub fn pulse_opacity(progress: f32) -> f32 {
    if progress < 0.5 {
        eased_segment(progress, 0.0, 0.5, 1.0, 0.55)
    } else {
        eased_segment(progress, 0.5, 1.0, 0.55, 1.0)
    }
}

pub struct TwinkleFrame {
    pub opacity: f32,
    pub scale: f32,
    pub rotation_degrees: f32,
}

pub fn twinkle(progress: f32) -> TwinkleFrame {
    let amount = if progress < 0.5 {
        eased_segment(progress, 0.0, 0.5, 0.0, 1.0)
    } else {
        eased_segment(progress, 0.5, 1.0, 1.0, 0.0)
    };
    TwinkleFrame {
        opacity: amount,
        scale: 0.3 + 0.7 * amount,
        rotation_degrees: 45.0 * amount,
    }
}

pub fn shimmer_offset(progress: f32) -> f32 {
    if progress < 0.6 {
        eased_segment(progress, 0.0, 0.6, -1.0, 1.0)
    } else {
        1.0
    }
}

pub fn shift_position(progress: f32) -> f32 {
    if progress < 0.5 {
        eased_segment(progress, 0.0, 0.5, 0.0, 1.0)
    } else {
        eased_segment(progress, 0.5, 1.0, 1.0, 0.0)
    }
}

pub struct SeededRandom {
    state: u32,
}

impl SeededRandom {
    pub fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    pub fn next_value(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut mixed = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        mixed = (mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(61 | mixed))) ^ mixed;
        ((mixed ^ (mixed >> 14)) as f64 / 4_294_967_296.0) as f32
    }
}

pub struct SparkleTiming {
    pub duration_ms: f64,
    pub delay_ms: f64,
}

pub fn sparkle_timing(base_duration_ms: Option<u32>, random: &mut SeededRandom) -> SparkleTiming {
    let base = f64::from(base_duration_ms.unwrap_or(2000));
    let duration_ms = (base * (0.6 + f64::from(random.next_value()) * 0.8)).round();
    let delay_ms = -(f64::from(random.next_value()) * duration_ms).round();
    SparkleTiming {
        duration_ms,
        delay_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_random_matches_the_electron_mulberry32() {
        let mut random = SeededRandom::new(1);
        let first = random.next_value();
        let second = random.next_value();
        assert!((first - 0.627_073_9).abs() < 1e-5, "{first}");
        assert!((second - 0.002_735_721_2).abs() < 1e-5, "{second}");
    }

    #[test]
    fn keyframes_hit_their_css_values() {
        assert!((pulse_opacity(0.0) - 1.0).abs() < 1e-4);
        assert!((pulse_opacity(0.5) - 0.55).abs() < 1e-4);
        assert!((twinkle(0.5).opacity - 1.0).abs() < 1e-4);
        assert!(twinkle(0.0).opacity.abs() < 1e-4);
        assert!((shimmer_offset(0.0) + 1.0).abs() < 1e-4);
        assert!((shimmer_offset(0.8) - 1.0).abs() < 1e-4);
        assert!((shift_position(0.5) - 1.0).abs() < 1e-4);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
    }
}
