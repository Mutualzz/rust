const NICE_STEPS: [f64; 5] = [1.0, 2.0, 2.5, 5.0, 10.0];

pub fn nice_ticks(max_value: f64, tick_count: usize) -> Vec<f64> {
    if !max_value.is_finite() || max_value <= 0.0 {
        return vec![0.0, 1.0];
    }
    let raw_step = max_value / tick_count as f64;
    let magnitude = 10f64.powf(raw_step.log10().floor());
    let step = NICE_STEPS
        .iter()
        .find(|nice| *nice * magnitude >= raw_step)
        .copied()
        .unwrap_or(10.0)
        * magnitude;
    let mut ticks = Vec::new();
    let mut tick = 0.0;
    while tick <= max_value + step / 2.0 {
        ticks.push(round_tick(tick));
        tick += step;
    }
    if let Some(last) = ticks.last().copied()
        && last < max_value
    {
        ticks.push(round_tick(last + step));
    }
    ticks
}

fn round_tick(value: f64) -> f64 {
    (value * 1e10).round() / 1e10
}

pub fn label_tick_indexes(count: usize, max_ticks: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    if count <= max_ticks {
        return (0..count).collect();
    }
    let step = (count - 1) as f64 / (max_ticks - 1) as f64;
    (0..max_ticks)
        .map(|i| (i as f64 * step).round() as usize)
        .collect()
}

pub fn default_format_value(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_use_nice_steps_and_cover_the_maximum() {
        assert_eq!(nice_ticks(12.0, 4), vec![0.0, 5.0, 10.0, 15.0]);
        assert_eq!(nice_ticks(100.0, 4), vec![0.0, 25.0, 50.0, 75.0, 100.0]);
        assert_eq!(nice_ticks(0.0, 4), vec![0.0, 1.0]);
    }

    #[test]
    fn tick_indexes_spread_from_first_to_last() {
        assert_eq!(label_tick_indexes(3, 6), vec![0, 1, 2]);
        assert_eq!(label_tick_indexes(30, 6), vec![0, 6, 12, 17, 23, 29]);
        assert!(label_tick_indexes(0, 6).is_empty());
    }

    #[test]
    fn values_keep_at_most_one_decimal() {
        assert_eq!(default_format_value(3.0), "3");
        assert_eq!(default_format_value(2.25), "2.3");
    }
}
