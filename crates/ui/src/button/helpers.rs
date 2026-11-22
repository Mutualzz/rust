use gpui::Hsla;
use mutualzz_ui_core::{
    ColorValue, Theme, ThemeVarColor, Variant, is_light, negate, resolve_color, with_alpha,
};

use super::types::ButtonColor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonContainerStyles {
    pub background: Option<Hsla>,
    pub border_color: Option<Hsla>,
    pub text_color: Hsla,
    pub hover_background: Option<Hsla>,
    pub hover_border_color: Option<Hsla>,
    pub active_background: Option<Hsla>,
    pub disabled_background: Option<Hsla>,
    pub disabled_border_color: Option<Hsla>,
}

pub(crate) fn resolve_button_color(color: ButtonColor, theme: &Theme) -> Hsla {
    let resolved = match color {
        ButtonColor::Custom(color) => color,
        ButtonColor::Theme(ThemeVarColor::Text) => theme.typography.colors.primary,
        ButtonColor::Theme(ThemeVarColor::Color(color)) => {
            resolve_color(ColorValue::Theme(color), theme)
        }
    };
    Hsla { a: 1.0, ..resolved }
}

fn solid_text_color(theme: &Theme, background: Hsla) -> Hsla {
    let primary = theme.typography.colors.primary;
    if is_light(background) {
        negate(primary)
    } else {
        primary
    }
}

pub fn resolve_button_container_styles(
    theme: &Theme,
    color: ButtonColor,
    text_color: Option<ColorValue>,
    variant: Variant,
    disabled: bool,
    selected: bool,
) -> ButtonContainerStyles {
    let resolved_color = resolve_button_color(color, theme);
    let resolved_text_color = text_color.map(|text_color| resolve_color(text_color, theme));
    let alpha = |percent| Some(with_alpha(resolved_color, percent));
    let interactive = |styles: Option<Hsla>| if disabled { None } else { styles };
    let subtle_hover = |default_percent| {
        if resolved_text_color.is_some() {
            alpha(5)
        } else {
            alpha(default_percent)
        }
    };

    match variant {
        Variant::Solid => ButtonContainerStyles {
            background: if selected {
                alpha(70)
            } else {
                Some(resolved_color)
            },
            border_color: None,
            text_color: resolved_text_color
                .unwrap_or_else(|| solid_text_color(theme, resolved_color)),
            hover_background: interactive(alpha(80)),
            hover_border_color: None,
            active_background: interactive(alpha(70)),
            disabled_background: alpha(50),
            disabled_border_color: None,
        },
        Variant::Outlined => ButtonContainerStyles {
            background: if selected { alpha(30) } else { None },
            border_color: Some(resolved_color),
            text_color: resolved_text_color.unwrap_or(resolved_color),
            hover_background: interactive(subtle_hover(20)),
            hover_border_color: interactive(Some(resolved_color)),
            active_background: interactive(alpha(30)),
            disabled_background: None,
            disabled_border_color: alpha(30),
        },
        Variant::Plain => ButtonContainerStyles {
            background: if selected { alpha(30) } else { None },
            border_color: None,
            text_color: resolved_text_color.unwrap_or(resolved_color),
            hover_background: interactive(subtle_hover(20)),
            hover_border_color: None,
            active_background: interactive(alpha(30)),
            disabled_background: None,
            disabled_border_color: None,
        },
        Variant::Soft => ButtonContainerStyles {
            background: if selected { alpha(40) } else { alpha(15) },
            border_color: None,
            text_color: resolved_text_color.unwrap_or(resolved_color),
            hover_background: interactive(subtle_hover(30)),
            hover_border_color: None,
            active_background: interactive(alpha(40)),
            disabled_background: alpha(5),
            disabled_border_color: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::{Color, base_dark_theme};

    use super::*;

    #[test]
    fn plain_is_transparent_with_a_twenty_percent_hover() {
        let theme = base_dark_theme();
        let styles = resolve_button_container_styles(
            &theme,
            ButtonColor::from(Color::Success),
            None,
            Variant::Plain,
            false,
            false,
        );
        assert_eq!(styles.background, None);
        assert_eq!(styles.text_color, theme.colors.success);
        let hover = styles.hover_background.unwrap();
        assert!((hover.a - 0.2).abs() < f32::EPSILON);
        assert!((styles.active_background.unwrap().a - 0.3).abs() < f32::EPSILON);
    }

    #[test]
    fn disabled_drops_hover_and_active_states() {
        let theme = base_dark_theme();
        let styles = resolve_button_container_styles(
            &theme,
            ButtonColor::from(Color::Primary),
            None,
            Variant::Solid,
            true,
            false,
        );
        assert_eq!(styles.hover_background, None);
        assert_eq!(styles.active_background, None);
        assert!((styles.disabled_background.unwrap().a - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn text_alias_resolves_to_primary_typography() {
        let theme = base_dark_theme();
        let styles = resolve_button_container_styles(
            &theme,
            ButtonColor::Theme(ThemeVarColor::Text),
            None,
            Variant::Plain,
            false,
            false,
        );
        assert_eq!(styles.text_color, theme.typography.colors.primary);
    }
}
