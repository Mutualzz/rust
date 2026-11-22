use mutualzz_ui_core::{Hsva, parse_css_color, parse_linear_gradient, random_hex_color};

pub const MAX_GRADIENT_STOPS: usize = 5;
const MIN_STOP_GAP_PERCENT: f64 = 1.0;
const DEFAULT_SOLID_ANGLE: f32 = 90.0;
const DEFAULT_GRADIENT_ANGLE: f32 = 180.0;
const ADDED_STOP_HUE_SHIFT: f32 = 40.0;
const POSITION_SNAP: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub id: u64,
    pub hsva: Hsva,
    pub position: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedPickerValue {
    pub angle: f32,
    pub colors: Vec<(Hsva, f64)>,
}

pub fn is_gradient_value(value: &str) -> bool {
    parse_linear_gradient(value).is_some()
}

fn gradient_angle(value: &str) -> f32 {
    let Some(inner) = value.trim().strip_prefix("linear-gradient(") else {
        return DEFAULT_GRADIENT_ANGLE;
    };
    let first = inner.split(',').next().unwrap_or_default().trim();
    first
        .strip_suffix("deg")
        .and_then(|degrees| degrees.trim().parse::<f32>().ok())
        .unwrap_or(DEFAULT_GRADIENT_ANGLE)
}

fn solid_hsva(value: &str) -> Hsva {
    parse_css_color(value)
        .map(Hsva::from_hsla)
        .or_else(|| Hsva::from_hex(&random_hex_color()))
        .unwrap_or(Hsva {
            h: 0.0,
            s: 0.0,
            v: 0.0,
            alpha: 1.0,
        })
}

pub fn parse_picker_value(value: &str) -> ParsedPickerValue {
    if let Some(gradient) = parse_linear_gradient(value) {
        return ParsedPickerValue {
            angle: gradient_angle(value),
            colors: gradient
                .stops
                .into_iter()
                .map(|stop| {
                    (
                        Hsva::from_hsla(stop.color),
                        f64::from(stop.position) * 100.0,
                    )
                })
                .collect(),
        };
    }
    ParsedPickerValue {
        angle: DEFAULT_SOLID_ANGLE,
        colors: vec![(solid_hsva(value), 0.0)],
    }
}

pub fn first_color_hex(value: &str) -> Option<String> {
    let parsed = parse_picker_value(value);
    parsed.colors.first().map(|(hsva, _position)| hsva.to_hex())
}

pub fn stop_hex(hsva: Hsva) -> String {
    hsva.to_hex().to_uppercase()
}

fn format_angle(angle: f32) -> String {
    if angle.fract() == 0.0 {
        format!("{}", angle as i64)
    } else {
        format!("{angle}")
    }
}

fn is_exact_one_decimal_tie(value: f64) -> bool {
    let bits = value.abs().to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let (mantissa, exponent) = if exponent_bits == 0 {
        (fraction << 1, -1075)
    } else {
        (fraction | 0x0010_0000_0000_0000, exponent_bits - 1075)
    };
    if exponent >= 0 || mantissa == 0 {
        return false;
    }
    let scaled = 20u128 * u128::from(mantissa);
    scaled.trailing_zeros() as i32 == -exponent
}

pub fn js_to_fixed_one(value: f64) -> String {
    if is_exact_one_decimal_tie(value) {
        let rounded = (value * 10.0).abs().ceil().copysign(value) / 10.0;
        return format!("{rounded:.1}");
    }
    format!("{value:.1}")
}

pub fn to_linear_gradient(rotation: f32, stops: &[GradientStop]) -> String {
    let parts: Vec<String> = stops
        .iter()
        .map(|stop| {
            format!(
                "{} {}%",
                stop_hex(stop.hsva),
                js_to_fixed_one(stop.position)
            )
        })
        .collect();
    format!(
        "linear-gradient({}deg, {})",
        format_angle(rotation),
        parts.join(", ")
    )
}

pub fn sort_stops(stops: &mut [GradientStop]) {
    stops.sort_by(|left, right| {
        left.position
            .total_cmp(&right.position)
            .then(left.id.cmp(&right.id))
    });
}

pub fn sort_stops_stable(stops: &mut [GradientStop]) {
    stops.sort_by(|left, right| left.position.total_cmp(&right.position));
}

pub fn snap_position(value: f64) -> f64 {
    ((value / POSITION_SNAP).round() * POSITION_SNAP).clamp(0.0, 100.0)
}

pub fn enforce_min_gap(stops: &[GradientStop], active_id: u64, desired: f64) -> f64 {
    let mut sorted = stops.to_vec();
    sort_stops_stable(&mut sorted);
    let Some(index) = sorted.iter().position(|stop| stop.id == active_id) else {
        return desired;
    };
    let min = index
        .checked_sub(1)
        .and_then(|left| sorted.get(left))
        .map_or(0.0, |left| left.position + MIN_STOP_GAP_PERCENT);
    let max = sorted
        .get(index + 1)
        .map_or(100.0, |right| right.position - MIN_STOP_GAP_PERCENT);
    let gapped = if desired > max {
        max
    } else if desired < min {
        min
    } else {
        desired
    };
    gapped.clamp(0.0, 100.0)
}

pub fn inserted_stop_position(stops: &[GradientStop], anchor_id: u64) -> f64 {
    let mut sorted = stops.to_vec();
    sorted.sort_by(|left, right| left.position.total_cmp(&right.position));
    let anchor_index = sorted
        .iter()
        .position(|stop| stop.id == anchor_id)
        .unwrap_or(0);
    let Some(current) = sorted.get(anchor_index) else {
        return 50.0;
    };
    match sorted.get(anchor_index + 1) {
        Some(next) => (current.position + next.position) / 2.0,
        None => (current.position + (100.0 - current.position) / 2.0).min(100.0),
    }
}

pub fn added_stop_hsva(base: Hsva) -> Hsva {
    Hsva {
        h: (base.h + ADDED_STOP_HUE_SHIFT) % 360.0,
        ..base
    }
}

pub fn random_linear_gradient(angle: u32) -> String {
    format!(
        "linear-gradient({angle}deg, {}, {})",
        random_hex_color(),
        random_hex_color()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(id: u64, position: f64) -> GradientStop {
        GradientStop {
            id,
            hsva: Hsva::from_hex("#ff0000").expect("hex"),
            position,
        }
    }

    #[test]
    fn parses_gradients_and_solids_like_build_picker_gradient_stops() {
        let parsed = parse_picker_value("linear-gradient(135deg, #0f2027, #203a43, #2c5364)");
        assert_eq!(parsed.angle, 135.0);
        let positions: Vec<f64> = parsed
            .colors
            .iter()
            .map(|(_hsva, position)| *position)
            .collect();
        assert_eq!(positions, vec![0.0, 50.0, 100.0]);
        let explicit = parse_picker_value("linear-gradient(90deg, #000000 10%, #ffffff 80%)");
        assert!((explicit.colors[1].1 - 80.0).abs() < 1e-4);
        let solid = parse_picker_value("#ff0000");
        assert_eq!(solid.angle, 90.0);
        assert_eq!(solid.colors.len(), 1);
        assert_eq!(solid.colors[0].0.to_hex(), "#ff0000");
    }

    #[test]
    fn writes_gradients_like_construct_linear_gradient() {
        let stops = vec![stop(1, 0.0), stop(2, 52.25)];
        assert_eq!(
            to_linear_gradient(90.0, &stops),
            "linear-gradient(90deg, #FF0000 0.0%, #FF0000 52.3%)"
        );
    }

    #[test]
    fn one_decimal_rounding_matches_javascript_to_fixed() {
        assert_eq!(js_to_fixed_one(52.25), "52.3");
        assert_eq!(js_to_fixed_one(0.05), "0.1");
        assert_eq!(js_to_fixed_one(12.35), "12.3");
        assert_eq!(js_to_fixed_one(1.45), "1.4");
        assert_eq!(js_to_fixed_one(100.0), "100.0");
        assert_eq!(js_to_fixed_one(0.0), "0.0");
    }

    #[test]
    fn stops_keep_a_one_percent_gap_from_their_neighbours() {
        let stops = vec![stop(1, 0.0), stop(2, 50.0), stop(3, 100.0)];
        assert_eq!(enforce_min_gap(&stops, 2, 0.0), 1.0);
        assert_eq!(enforce_min_gap(&stops, 2, 100.0), 99.0);
        assert_eq!(enforce_min_gap(&stops, 2, 30.0), 30.0);
        assert_eq!(enforce_min_gap(&stops, 1, 70.0), 49.0);
    }

    #[test]
    fn positions_never_leave_zero_to_one_hundred() {
        let crowded_end = vec![stop(1, 100.0), stop(2, 100.0)];
        assert_eq!(enforce_min_gap(&crowded_end, 2, 100.0), 100.0);
        let crowded_start = vec![stop(1, 0.0), stop(2, 0.0)];
        assert_eq!(enforce_min_gap(&crowded_start, 1, 0.0), 0.0);
        assert_eq!(snap_position(100.0), 100.0);
        assert!(snap_position(99.96) <= 100.0);
    }

    #[test]
    fn new_stops_go_halfway_to_the_next_stop_or_the_end() {
        let stops = vec![stop(1, 0.0), stop(2, 100.0)];
        assert_eq!(inserted_stop_position(&stops, 1), 50.0);
        assert_eq!(inserted_stop_position(&stops, 2), 100.0);
        let single = vec![stop(1, 40.0)];
        assert_eq!(inserted_stop_position(&single, 1), 70.0);
    }

    #[test]
    fn sorting_breaks_position_ties_by_id() {
        let mut stops = vec![stop(3, 50.0), stop(1, 50.0), stop(2, 10.0)];
        sort_stops(&mut stops);
        let ids: Vec<u64> = stops.iter().map(|stop| stop.id).collect();
        assert_eq!(ids, vec![2, 1, 3]);
    }
}
