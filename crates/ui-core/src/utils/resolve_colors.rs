use gpui::{Hsla, transparent_black};

use crate::types::{Color, ColorValue, Theme, TypographyColor, TypographyColorValue};
use crate::utils::color_utils::{darken, is_light};

const CONTRAST_DARKEN_RATIO: f32 = 0.7;

pub fn resolve_color(color: ColorValue, theme: &Theme) -> Hsla {
    match color {
        ColorValue::Custom(color) => color,
        ColorValue::Theme(Color::Primary) => theme.colors.primary,
        ColorValue::Theme(Color::Neutral) => theme.colors.neutral,
        ColorValue::Theme(Color::Success) => theme.colors.success,
        ColorValue::Theme(Color::Danger) => theme.colors.danger,
        ColorValue::Theme(Color::Warning) => theme.colors.warning,
        ColorValue::Theme(Color::Info) => theme.colors.info,
    }
}

pub fn resolve_typography_color(color: TypographyColorValue, theme: &Theme) -> Option<Hsla> {
    let colors = theme.typography.colors;
    match color {
        TypographyColorValue::Custom(color) => Some(color),
        TypographyColorValue::Theme(TypographyColor::Primary) => Some(colors.primary),
        TypographyColorValue::Theme(TypographyColor::Secondary) => Some(colors.secondary),
        TypographyColorValue::Theme(TypographyColor::Accent) => Some(colors.accent),
        TypographyColorValue::Theme(TypographyColor::Muted) => Some(colors.muted),
        TypographyColorValue::Theme(TypographyColor::Transparent) => Some(transparent_black()),
        TypographyColorValue::Theme(TypographyColor::Inherit) => None,
    }
}

pub fn contrast_color(theme: &Theme, background: Hsla) -> Hsla {
    if is_light(background) {
        darken(background, CONTRAST_DARKEN_RATIO)
    } else {
        theme.typography.colors.primary
    }
}
