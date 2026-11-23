use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use gpui::{Hsla, Rgba, SharedString};
use mutualzz_protocol::{ApiTheme, ApiTypographyLevel};
use mutualzz_themes::{ThemePlatform, build_built_in_themes};
use mutualzz_ui_core::{
    ColorLike, CommonColors, GradientStop, LinearGradient, Theme, ThemeColors, ThemeKind,
    ThemeStyle, ThemeTypography, ThemeWallpaper, TypographyColors, TypographyLevel,
    TypographyLevels, TypographyStyle, base_dark_theme, base_light_theme, is_valid_gradient,
    parse_css_color, parse_linear_gradient,
};

static BUILT_IN_THEMES: LazyLock<Vec<Theme>> =
    LazyLock::new(|| build_built_in_themes(ThemePlatform::Desktop));

static GRADIENT_STOPS: LazyLock<Mutex<HashMap<String, &'static [GradientStop]>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn find_theme(theme_id: &str) -> Option<&'static Theme> {
    BUILT_IN_THEMES
        .iter()
        .find(|theme| theme.id.as_ref() == theme_id)
}

pub fn built_in_themes() -> &'static [Theme] {
    &BUILT_IN_THEMES
}

pub fn resolve_theme(theme_id: &str, custom_themes: &[ApiTheme]) -> Option<Theme> {
    custom_themes
        .iter()
        .find(|theme| theme.id == theme_id)
        .map(build_custom_theme)
        .or_else(|| find_theme(theme_id).cloned())
}

fn hex_string(color: Hsla) -> String {
    let rgba = Rgba::from(color);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b),
        channel(rgba.a)
    )
}

fn interned_stops(css: &str) -> Option<(f32, &'static [GradientStop], Hsla)> {
    let fill = parse_linear_gradient(css)?;
    let last = fill.stops.last()?.color;
    let angle = fill.angle_degrees;
    let mut cache = GRADIENT_STOPS.lock().ok()?;
    if let Some(stops) = cache.get(css) {
        return Some((angle, stops, last));
    }
    let stops: Vec<GradientStop> = fill
        .stops
        .iter()
        .map(|stop| GradientStop {
            color: Box::leak(hex_string(stop.color).into_boxed_str()),
            percent: stop.position * 100.0,
        })
        .collect();
    let leaked: &'static [GradientStop] = Box::leak(stops.into_boxed_slice());
    cache.insert(css.to_owned(), leaked);
    Some((angle, leaked, last))
}

fn color_like(css: &str, fallback: ColorLike) -> ColorLike {
    if is_valid_gradient(css)
        && let Some((angle_degrees, stops, final_stop)) = interned_stops(css)
    {
        return ColorLike::LinearGradient(LinearGradient {
            angle_degrees,
            stops,
            final_stop,
        });
    }
    parse_css_color(css).map_or(fallback, ColorLike::Solid)
}

fn solid(css: &str, fallback: Hsla) -> Hsla {
    if is_valid_gradient(css) {
        return parse_linear_gradient(css)
            .and_then(|fill| fill.first_color())
            .unwrap_or(fallback);
    }
    parse_css_color(css).unwrap_or(fallback)
}

fn level_for_name(name: &str) -> Option<TypographyLevel> {
    Some(match name {
        "label-xs" => TypographyLevel::LabelXs,
        "label-sm" => TypographyLevel::LabelSm,
        "body-xs" => TypographyLevel::BodyXs,
        "body-sm" => TypographyLevel::BodySm,
        "body-md" => TypographyLevel::BodyMd,
        "body-lg" => TypographyLevel::BodyLg,
        "title-sm" => TypographyLevel::TitleSm,
        "title-md" => TypographyLevel::TitleMd,
        "title-lg" => TypographyLevel::TitleLg,
        "h1" => TypographyLevel::H1,
        "h2" => TypographyLevel::H2,
        "h3" => TypographyLevel::H3,
        "h4" => TypographyLevel::H4,
        "h5" => TypographyLevel::H5,
        "h6" => TypographyLevel::H6,
        "display-xs" => TypographyLevel::DisplayXs,
        "display-sm" => TypographyLevel::DisplaySm,
        "display-md" => TypographyLevel::DisplayMd,
        "display-lg" => TypographyLevel::DisplayLg,
        _ => return None,
    })
}

fn css_number(value: &serde_json::Value) -> Option<(f32, &str)> {
    match value {
        serde_json::Value::Number(number) => number.as_f64().map(|number| (number as f32, "")),
        serde_json::Value::String(text) => {
            let text = text.trim();
            let unit_start = text
                .find(|character: char| character.is_ascii_alphabetic() || character == '%')
                .unwrap_or(text.len());
            text[..unit_start]
                .trim()
                .parse::<f32>()
                .ok()
                .map(|number| (number, &text[unit_start..]))
        }
        _ => None,
    }
}

fn font_weight_value(value: &serde_json::Value) -> Option<f32> {
    match value {
        serde_json::Value::String(text) if text.trim() == "bold" => Some(700.0),
        serde_json::Value::String(text) if text.trim() == "normal" => Some(400.0),
        other => css_number(other).map(|(number, _unit)| number),
    }
}

fn resolve_level(base: TypographyStyle, level: &ApiTypographyLevel) -> TypographyStyle {
    let font_size = level
        .font_size
        .map(|size| size as f32)
        .filter(|size| *size > 0.0)
        .unwrap_or(base.font_size);
    let line_height = level
        .line_height
        .as_ref()
        .and_then(css_number)
        .and_then(|(number, unit)| match unit {
            "" | "em" => Some(number),
            "px" => Some(number / font_size),
            "%" => Some(number / 100.0),
            "rem" => Some(number * 16.0 / font_size),
            _ => None,
        })
        .unwrap_or(base.line_height);
    let font_weight = level
        .font_weight
        .as_ref()
        .and_then(font_weight_value)
        .unwrap_or(base.font_weight);
    let letter_spacing_em = level
        .letter_spacing
        .as_ref()
        .and_then(css_number)
        .and_then(|(number, unit)| match unit {
            "em" => Some(number),
            "" | "px" => Some(number / font_size),
            "rem" => Some(number * 16.0 / font_size),
            _ => None,
        })
        .unwrap_or(base.letter_spacing_em);
    TypographyStyle {
        font_size,
        line_height,
        font_weight,
        letter_spacing_em,
    }
}

fn merge_levels(
    base: TypographyLevels,
    overrides: &std::collections::BTreeMap<String, ApiTypographyLevel>,
) -> TypographyLevels {
    let mut levels = base;
    for (name, level) in overrides {
        let Some(typography_level) = level_for_name(name) else {
            continue;
        };
        let resolved = resolve_level(base.get(typography_level), level);
        *levels.get_mut(typography_level) = resolved;
    }
    levels
}

pub fn build_custom_theme(api: &ApiTheme) -> Theme {
    let kind = if api.kind == "light" {
        ThemeKind::Light
    } else {
        ThemeKind::Dark
    };
    let base = match kind {
        ThemeKind::Dark => base_dark_theme(),
        ThemeKind::Light => base_light_theme(),
    };
    let colors = &api.colors;
    let typography = &api.typography.colors;
    Theme {
        id: SharedString::from(api.id.clone()),
        name: SharedString::from(api.name.clone()),
        description: SharedString::from(api.description.clone().unwrap_or_default()),
        adaptive: api.adaptive,
        kind,
        style: if api.style == "gradient" {
            ThemeStyle::Gradient
        } else {
            ThemeStyle::Normal
        },
        colors: ThemeColors {
            common: colors
                .common
                .as_ref()
                .map_or(base.colors.common, |common| CommonColors {
                    white: solid(&common.white, base.colors.common.white),
                    black: solid(&common.black, base.colors.common.black),
                }),
            primary: solid(&colors.primary, base.colors.primary),
            neutral: solid(&colors.neutral, base.colors.neutral),
            background: color_like(&colors.background, base.colors.background),
            surface: color_like(&colors.surface, base.colors.surface),
            danger: solid(&colors.danger, base.colors.danger),
            warning: solid(&colors.warning, base.colors.warning),
            success: solid(&colors.success, base.colors.success),
            info: solid(&colors.info, base.colors.info),
        },
        typography: ThemeTypography {
            levels: api
                .typography
                .levels
                .as_ref()
                .map_or(base.typography.levels, |levels| {
                    merge_levels(base.typography.levels, levels)
                }),
            colors: TypographyColors {
                primary: solid(&typography.primary, base.typography.colors.primary),
                secondary: solid(&typography.secondary, base.typography.colors.secondary),
                accent: solid(&typography.accent, base.typography.colors.accent),
                muted: solid(&typography.muted, base.typography.colors.muted),
            },
            ..base.typography
        },
        wallpaper: api.wallpaper.as_ref().map(theme_wallpaper_from_json),
        ..base
    }
}

fn theme_wallpaper_from_json(value: &serde_json::Value) -> ThemeWallpaper {
    let setting = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .map(|number| number.round().clamp(0.0, 255.0) as u8)
    };
    ThemeWallpaper {
        brightness: setting("brightness"),
        saturation: setting("saturation"),
        overlay: setting("overlay"),
        chrome: setting("chrome"),
        content: setting("content"),
        card: setting("card"),
        popout: setting("popout"),
        composer: setting("composer"),
        blur: setting("blur"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_levels_override_the_base_like_electron() {
        let overrides: std::collections::BTreeMap<String, ApiTypographyLevel> =
            serde_json::from_value(serde_json::json!({
                "body-md": {
                    "fontSize": 20,
                    "lineHeight": "30px",
                    "fontWeight": "bold",
                    "letterSpacing": 2
                },
                "h1": { "fontSize": 40, "lineHeight": 1.1, "fontWeight": 900, "letterSpacing": "-0.05em" },
                "not-a-level": { "fontSize": 99 }
            }))
            .unwrap();
        let base = base_dark_theme().typography.levels;
        let merged = merge_levels(base, &overrides);
        let body = merged.get(TypographyLevel::BodyMd);
        assert_eq!(body.font_size, 20.0);
        assert_eq!(body.line_height, 1.5);
        assert_eq!(body.font_weight, 700.0);
        assert_eq!(body.letter_spacing_em, 0.1);
        let heading = merged.get(TypographyLevel::H1);
        assert_eq!(heading.font_size, 40.0);
        assert_eq!(heading.line_height, 1.1);
        assert_eq!(heading.letter_spacing_em, -0.05);
        assert_eq!(
            merged.get(TypographyLevel::BodySm),
            base.get(TypographyLevel::BodySm)
        );
    }

    fn api_theme(background: &str) -> ApiTheme {
        serde_json::from_value(serde_json::json!({
            "id": "42",
            "name": "Custom",
            "type": "light",
            "style": "gradient",
            "colors": {
                "common": { "white": "#ffffff", "black": "#000000" },
                "primary": "#ff0000",
                "neutral": "#808080",
                "background": background,
                "surface": "#eeeeee",
                "danger": "#ff0000",
                "warning": "#ffaa00",
                "info": "#0000ff",
                "success": "not-a-color"
            },
            "typography": {
                "fontFamily": "Rubik",
                "colors": {
                    "primary": "#111111",
                    "secondary": "#222222",
                    "accent": "#333333",
                    "muted": "#444444"
                }
            }
        }))
        .expect("theme")
    }

    #[test]
    fn custom_themes_parse_gradients_and_fall_back_on_bad_colors() {
        let theme = build_custom_theme(&api_theme(
            "linear-gradient(90deg, #000000 0%, #ffffff 100%)",
        ));
        assert_eq!(theme.kind, ThemeKind::Light);
        assert_eq!(theme.style, ThemeStyle::Gradient);
        assert_eq!(theme.colors.success, base_light_theme().colors.success);
        match theme.colors.background {
            ColorLike::LinearGradient(gradient) => {
                assert_eq!(gradient.angle_degrees, 90.0);
                assert_eq!(gradient.stops.len(), 2);
                assert_eq!(gradient.stops[1].percent, 100.0);
            }
            ColorLike::Solid(_) => panic!("expected a gradient"),
        }
        let solid_theme = build_custom_theme(&api_theme("#123456"));
        assert!(matches!(solid_theme.colors.background, ColorLike::Solid(_)));
    }

    #[test]
    fn custom_themes_win_over_built_ins_with_the_same_id() {
        let custom = vec![api_theme("#123456")];
        assert_eq!(
            resolve_theme("42", &custom).map(|theme| theme.name),
            Some(SharedString::from("Custom"))
        );
        assert!(resolve_theme("missing", &custom).is_none());
    }
}
