use mutualzz_ui_core::{Hsva, parse_css_color, parse_linear_gradient, random_hex_color};

pub const MAX_GRADIENT_STOPS: usize = 5;
const MIN_STOP_GAP_PERCENT: f64 = 1.0;
const DEFAULT_SOLID_ANGLE: f32 = 90.0;
const DEFAULT_GRADIENT_ANGLE: f32 = 180.0;
const ADDED_STOP_HUE_SHIFT: f32 = 40.0;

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
    let mut sorted = stops.to_vec();
    sort_stops_stable(&mut sorted);
    let parts: Vec<String> = sorted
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

pub fn sort_stops_stable(stops: &mut [GradientStop]) {
    stops.sort_by(|left, right| left.position.total_cmp(&right.position));
}

pub fn clamp_stop_position(stops: &[GradientStop], active_id: u64, desired: f64) -> f64 {
    let mut sorted = stops.to_vec();
    sort_stops_stable(&mut sorted);
    let Some(index) = sorted.iter().position(|stop| stop.id == active_id) else {
        return desired.clamp(0.0, 100.0);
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

pub fn insert_gradient_stop(
    stops: &[GradientStop],
    anchor_id: u64,
    added_id: u64,
) -> Option<Vec<GradientStop>> {
    if stops.len() >= MAX_GRADIENT_STOPS {
        return None;
    }
    let mut sorted = stops.to_vec();
    sort_stops_stable(&mut sorted);
    let anchor_index = sorted
        .iter()
        .position(|stop| stop.id == anchor_id)
        .unwrap_or(0);
    let anchor = *sorted.get(anchor_index)?;
    let position = match (
        sorted.get(anchor_index + 1),
        anchor_index
            .checked_sub(1)
            .and_then(|index| sorted.get(index)),
    ) {
        (Some(next), _) => (anchor.position + next.position) / 2.0,
        (None, Some(previous)) => (previous.position + anchor.position) / 2.0,
        (None, None) if anchor.position >= 100.0 => 0.0,
        (None, None) => 100.0,
    };
    sorted.push(GradientStop {
        id: added_id,
        hsva: Hsva {
            h: (anchor.hsva.h + ADDED_STOP_HUE_SHIFT) % 360.0,
            alpha: 1.0,
            ..anchor.hsva
        },
        position,
    });
    sort_stops_stable(&mut sorted);
    Some(sorted)
}

pub fn remove_gradient_stop(
    stops: &[GradientStop],
    remove_id: u64,
) -> Option<(Vec<GradientStop>, u64)> {
    if stops.len() <= 1 {
        return None;
    }
    let mut sorted = stops.to_vec();
    sort_stops_stable(&mut sorted);
    let removed_index = sorted.iter().position(|stop| stop.id == remove_id)?;
    sorted.remove(removed_index);
    let selected = sorted.get(removed_index.min(sorted.len() - 1))?.id;
    Some((sorted, selected))
}

pub fn gradient_stop_hexes(value: &str) -> Vec<String> {
    parse_picker_value(value)
        .colors
        .into_iter()
        .map(|(hsva, _position)| hsva.to_hex())
        .collect()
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
    fn stops_keep_a_one_percent_gap_from_their_neighbors() {
        let stops = vec![stop(1, 0.0), stop(2, 50.0), stop(3, 100.0)];
        assert_eq!(clamp_stop_position(&stops, 2, 0.0), 1.0);
        assert_eq!(clamp_stop_position(&stops, 2, 120.0), 99.0);
        assert_eq!(clamp_stop_position(&stops, 2, 30.0), 30.0);
        assert_eq!(clamp_stop_position(&stops, 1, 70.0), 49.0);
    }

    #[test]
    fn new_stops_go_between_the_anchor_and_its_neighbor() {
        let stops = vec![stop(1, 0.0), stop(2, 100.0)];
        let after_first = insert_gradient_stop(&stops, 1, 9).expect("inserted");
        assert_eq!(
            after_first
                .iter()
                .find(|stop| stop.id == 9)
                .map(|stop| stop.position),
            Some(50.0)
        );
        let after_last = insert_gradient_stop(&stops, 2, 9).expect("inserted");
        assert_eq!(
            after_last
                .iter()
                .find(|stop| stop.id == 9)
                .map(|stop| stop.position),
            Some(50.0)
        );
        let single = insert_gradient_stop(&[stop(1, 0.0)], 1, 9).expect("inserted");
        assert_eq!(single[1].position, 100.0);
        let full: Vec<GradientStop> = (0..5)
            .map(|index| stop(index, index as f64 * 20.0))
            .collect();
        assert!(insert_gradient_stop(&full, 0, 9).is_none());
    }

    #[test]
    fn removing_selects_the_next_stop_and_keeps_one() {
        let stops = vec![stop(1, 0.0), stop(2, 50.0), stop(3, 100.0)];
        let (remaining, selected) = remove_gradient_stop(&stops, 2).expect("removed");
        assert_eq!(remaining.len(), 2);
        assert_eq!(selected, 3);
        assert!(remove_gradient_stop(&[stop(1, 0.0)], 1).is_none());
    }

    #[test]
    fn gradients_are_written_in_position_order() {
        let mut blue = stop(2, 0.0);
        blue.hsva = Hsva::from_hex("#0000ff").expect("hex");
        let red = stop(1, 100.0);
        assert_eq!(
            to_linear_gradient(90.0, &[red, blue]),
            "linear-gradient(90deg, #0000FF 0.0%, #FF0000 100.0%)"
        );
    }
}
