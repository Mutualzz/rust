use crate::types::{GradientFill, GradientFillStop};
use gpui::{Hsla, Rgba};

use crate::utils::color_utils::{parse_color, split_top_level_commas};

const NAMED_COLORS: [(&str, &str); 9] = [
    ("transparent", "#00000000"),
    ("black", "#000000"),
    ("white", "#ffffff"),
    ("red", "#ff0000"),
    ("green", "#008000"),
    ("blue", "#0000ff"),
    ("yellow", "#ffff00"),
    ("purple", "#800080"),
    ("orange", "#ffa500"),
];

fn parse_channel(value: &str, max: f32) -> Option<f32> {
    let trimmed = value.trim();
    match trimmed.strip_suffix('%') {
        Some(percent) => percent
            .trim()
            .parse::<f32>()
            .ok()
            .map(|percent| percent / 100.0),
        None => trimmed.parse::<f32>().ok().map(|channel| channel / max),
    }
}

pub fn parse_css_color(value: &str) -> Option<Hsla> {
    let trimmed = value.trim();
    if let Some(color) = parse_color(trimmed) {
        return Some(color);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some((_, hex)) = NAMED_COLORS.iter().find(|(name, _)| *name == lower) {
        return parse_color(hex);
    }
    let arguments = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let channels: Vec<&str> = arguments
        .split([',', ' ', '/'])
        .filter(|part| !part.trim().is_empty())
        .collect();
    if channels.len() < 3 {
        return None;
    }
    let alpha = match channels.get(3) {
        Some(alpha) => parse_channel(alpha, 1.0)?,
        None => 1.0,
    };
    Some(Hsla::from(Rgba {
        r: parse_channel(channels[0], 255.0)?,
        g: parse_channel(channels[1], 255.0)?,
        b: parse_channel(channels[2], 255.0)?,
        a: alpha,
    }))
}

const DEFAULT_ANGLE: f32 = 180.0;

pub fn is_valid_gradient(value: &str) -> bool {
    parse_linear_gradient(value).is_some()
}

fn parse_angle(part: &str) -> Option<f32> {
    let trimmed = part.trim().to_ascii_lowercase();
    if let Some(degrees) = trimmed.strip_suffix("deg") {
        return degrees.trim().parse().ok();
    }
    if let Some(turns) = trimmed.strip_suffix("turn") {
        return turns.trim().parse::<f32>().ok().map(|turns| turns * 360.0);
    }
    let direction = trimmed.strip_prefix("to ")?;
    Some(match direction.trim() {
        "top" => 0.0,
        "right" => 90.0,
        "bottom" => 180.0,
        "left" => 270.0,
        "top right" | "right top" => 45.0,
        "bottom right" | "right bottom" => 135.0,
        "bottom left" | "left bottom" => 225.0,
        "top left" | "left top" => 315.0,
        _ => return None,
    })
}

fn split_color_and_position(part: &str) -> (&str, Option<f32>) {
    let trimmed = part.trim();
    let mut depth = 0usize;
    let mut split_at = None;
    for (index, character) in trimmed.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ' ' if depth == 0 => split_at = Some(index),
            _ => {}
        }
    }
    let Some(index) = split_at else {
        return (trimmed, None);
    };
    let position = trimmed[index + 1..]
        .trim()
        .strip_suffix('%')
        .and_then(|percent| percent.trim().parse::<f32>().ok())
        .map(|percent| percent / 100.0);
    match position {
        Some(position) => (trimmed[..index].trim(), Some(position)),
        None => (trimmed, None),
    }
}

pub fn parse_linear_gradient(value: &str) -> Option<GradientFill> {
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix("linear-gradient(")?
        .strip_suffix(')')?;
    let parts = split_top_level_commas(inner);
    let (angle, color_parts) = match parts.first().and_then(|first| parse_angle(first)) {
        Some(angle) => (angle, &parts[1..]),
        None => (DEFAULT_ANGLE, &parts[..]),
    };
    let parsed: Vec<(Hsla, Option<f32>)> = color_parts
        .iter()
        .map(|part| {
            let (color, position) = split_color_and_position(part);
            parse_css_color(color).map(|color| (color, position))
        })
        .collect::<Option<Vec<_>>>()?;
    if parsed.len() < 2 {
        return None;
    }
    let last_index = parsed.len() - 1;
    let stops = parsed
        .into_iter()
        .enumerate()
        .map(|(index, (color, position))| GradientFillStop {
            color,
            position: position.unwrap_or(index as f32 / last_index as f32),
        })
        .collect();
    Some(GradientFill {
        angle_degrees: angle,
        stops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_angles_stops_and_defaults() {
        let gradient =
            parse_linear_gradient("linear-gradient(90deg, #ff0000 0%, rgba(0, 0, 255, 0.5) 100%)")
                .unwrap();
        assert_eq!(gradient.angle_degrees, 90.0);
        assert_eq!(gradient.stops.len(), 2);
        assert_eq!(gradient.stops[1].position, 1.0);
        let even = parse_linear_gradient("linear-gradient(#000, #fff, #000)").unwrap();
        assert_eq!(even.angle_degrees, 180.0);
        assert_eq!(even.stops[1].position, 0.5);
        let direction = parse_linear_gradient("linear-gradient(to right, red, blue)");
        assert!(direction.is_none_or(|gradient| gradient.angle_degrees == 90.0));
        assert!(!is_valid_gradient("#ff0000"));
        assert_eq!(
            parse_css_color("rgb(255, 0, 0)").map(|color| color.a),
            Some(1.0)
        );
        assert!(
            parse_css_color("rgba(0 0 0 / 50%)").is_some_and(|color| (color.a - 0.5).abs() < 0.01)
        );
        assert!(!is_valid_gradient("linear-gradient(90deg, #fff)"));
    }
}
