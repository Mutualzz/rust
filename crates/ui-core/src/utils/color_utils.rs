use gpui::{BoxShadow, Hsla, Rgba, point, px};

use crate::types::ResolvedColorLike;

const ELEVATION_LIGHTNESS_STEP: f32 = 0.02;
const GRADIENT_ELEVATION_LIGHTNESS_STEP: f32 = 0.01;
const YIQ_LIGHT_THRESHOLD: f32 = 128.0;

pub fn parse_color(value: &str) -> Option<Hsla> {
    Rgba::try_from(value).ok().map(Hsla::from)
}

pub fn hex(value: &str) -> Hsla {
    parse_color(value).unwrap_or_else(|| panic!("invalid theme color {value:?}"))
}

pub(crate) fn parse_box_shadows(css: &str) -> Vec<BoxShadow> {
    if css.trim() == "none" {
        return Vec::new();
    }
    split_top_level_commas(css)
        .into_iter()
        .filter_map(parse_box_shadow)
        .collect()
}

pub(crate) fn split_top_level_commas(css: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (index, character) in css.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(css[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(css[start..].trim());
    parts
}

fn parse_box_shadow(shadow: &str) -> Option<BoxShadow> {
    let color_start = shadow.find("rgba(")?;
    let lengths: Vec<f32> = shadow[..color_start]
        .split_whitespace()
        .map(|length| length.trim_end_matches("px").parse())
        .collect::<Result<_, _>>()
        .ok()?;
    let [offset_x, offset_y, blur_radius, spread_radius] = lengths[..] else {
        return None;
    };
    let channels: Vec<f32> = shadow[color_start + "rgba(".len()..]
        .trim_end_matches(')')
        .split(',')
        .map(|channel| channel.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    let [red, green, blue, alpha] = channels[..] else {
        return None;
    };
    Some(BoxShadow {
        color: Hsla::from(Rgba {
            r: red / 255.0,
            g: green / 255.0,
            b: blue / 255.0,
            a: alpha,
        }),
        offset: point(px(offset_x), px(offset_y)),
        blur_radius: px(blur_radius),
        spread_radius: px(spread_radius),
        inset: false,
    })
}

pub fn random_hex_color() -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("#{:06X}", random & 0x00FF_FFFF)
}

fn shift_lightness(color: Hsla, elevation: f32, step: f32) -> Hsla {
    Hsla {
        l: (color.l + elevation * step).clamp(0.0, 1.0),
        ..color
    }
}

pub fn dynamic_elevation(color: Hsla, elevation: u8) -> Hsla {
    shift_lightness(color, f32::from(elevation), ELEVATION_LIGHTNESS_STEP)
}

pub fn dynamic_elevation_signed(color: Hsla, elevation: i8) -> Hsla {
    shift_lightness(color, f32::from(elevation), ELEVATION_LIGHTNESS_STEP)
}

pub fn dynamic_elevation_color_like(color: ResolvedColorLike, elevation: i8) -> ResolvedColorLike {
    match color {
        ResolvedColorLike::Solid(solid) => {
            ResolvedColorLike::Solid(dynamic_elevation_signed(solid, elevation))
        }
        ResolvedColorLike::Gradient(gradient) => {
            ResolvedColorLike::Gradient(gradient.map_colors(|stop| {
                shift_lightness(
                    stop,
                    f32::from(elevation),
                    GRADIENT_ELEVATION_LIGHTNESS_STEP,
                )
            }))
        }
    }
}

pub fn with_alpha(color: Hsla, alpha_percent: u8) -> Hsla {
    Hsla {
        a: f32::from(alpha_percent) / 100.0,
        ..color
    }
}

pub fn lighten(color: Hsla, ratio: f32) -> Hsla {
    Hsla {
        l: (color.l + color.l * ratio).clamp(0.0, 1.0),
        ..color
    }
}

pub fn darken(color: Hsla, ratio: f32) -> Hsla {
    Hsla {
        l: (color.l - color.l * ratio).clamp(0.0, 1.0),
        ..color
    }
}

pub fn negate(color: Hsla) -> Hsla {
    let rgba = Rgba::from(color);
    Hsla::from(Rgba {
        r: 1.0 - rgba.r,
        g: 1.0 - rgba.g,
        b: 1.0 - rgba.b,
        a: rgba.a,
    })
}

pub fn is_light(color: Hsla) -> bool {
    let rgba = Rgba::from(color);
    let yiq =
        (rgba.r * 255.0 * 2126.0 + rgba.g * 255.0 * 7152.0 + rgba.b * 255.0 * 722.0) / 10000.0;
    yiq >= YIQ_LIGHT_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_raises_lightness_by_two_points_per_level() {
        let base = Hsla {
            h: 0.5,
            s: 0.2,
            l: 0.1,
            a: 1.0,
        };
        let elevated = dynamic_elevation(base, 5);
        assert!((elevated.l - 0.2).abs() < f32::EPSILON);
        assert_eq!(dynamic_elevation(base, 50).l, 1.0);
    }

    #[test]
    fn light_matches_the_yiq_rule_from_the_color_library() {
        assert!(is_light(parse_color("#ffffff").unwrap()));
        assert!(!is_light(parse_color("#000000").unwrap()));
        assert!(is_light(parse_color("#ffff00").unwrap()));
        assert!(!is_light(parse_color("#0000ff").unwrap()));
    }

    #[test]
    fn parses_layered_css_box_shadows() {
        let shadows = parse_box_shadows(
            "0px 2px 1px -1px rgba(0,0,0,0.2),0px 1px 1px 0px rgba(0,0,0,0.14),0px 1px 3px 0px rgba(0,0,0,0.12)",
        );
        assert_eq!(shadows.len(), 3);
        assert_eq!(shadows[0].offset, point(px(0.0), px(2.0)));
        assert_eq!(shadows[0].blur_radius, px(1.0));
        assert_eq!(shadows[0].spread_radius, px(-1.0));
        assert!((shadows[2].color.a - 0.12).abs() < f32::EPSILON);
        assert!(parse_box_shadows("none").is_empty());
    }
}
