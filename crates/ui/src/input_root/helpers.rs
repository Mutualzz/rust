use gpui::Hsla;
use mutualzz_ui_core::{
    Color, ColorValue, Theme, TypographyColorValue, Variant, contrast_color, resolve_color,
    resolve_typography_color, with_alpha,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputInteractionStyles {
    pub background: Hsla,
    pub border_color: Option<Hsla>,
    pub ring_color: Option<Hsla>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputRootStyles {
    pub background: Option<Hsla>,
    pub text_color: Hsla,
    pub border_color: Option<Hsla>,
    pub hover: Option<InputInteractionStyles>,
    pub focus: Option<InputInteractionStyles>,
}

pub fn resolve_input_root_styles(
    theme: &Theme,
    color: ColorValue,
    text_color: TypographyColorValue,
    variant: Variant,
    error: bool,
    read_only: bool,
) -> InputRootStyles {
    let base = resolve_color(
        if error {
            ColorValue::Theme(Color::Danger)
        } else {
            color
        },
        theme,
    );
    let alpha = |percent| with_alpha(base, percent);
    let final_text_color =
        resolve_typography_color(text_color, theme).unwrap_or(theme.typography.colors.primary);
    let interactive = |styles: InputInteractionStyles| (!read_only).then_some(styles);

    match variant {
        Variant::Outlined => InputRootStyles {
            background: None,
            text_color: final_text_color,
            border_color: Some(base),
            hover: interactive(InputInteractionStyles {
                background: alpha(5),
                border_color: Some(alpha(50)),
                ring_color: None,
            }),
            focus: interactive(InputInteractionStyles {
                background: alpha(5),
                border_color: Some(base),
                ring_color: Some(alpha(20)),
            }),
        },
        Variant::Solid => InputRootStyles {
            background: Some(base),
            text_color: contrast_color(theme, base),
            border_color: None,
            hover: interactive(InputInteractionStyles {
                background: alpha(90),
                border_color: None,
                ring_color: None,
            }),
            focus: interactive(InputInteractionStyles {
                background: alpha(80),
                border_color: None,
                ring_color: Some(alpha(30)),
            }),
        },
        Variant::Soft => InputRootStyles {
            background: Some(alpha(10)),
            text_color: base,
            border_color: None,
            hover: interactive(InputInteractionStyles {
                background: alpha(15),
                border_color: None,
                ring_color: None,
            }),
            focus: interactive(InputInteractionStyles {
                background: alpha(20),
                border_color: None,
                ring_color: Some(alpha(20)),
            }),
        },
        Variant::Plain => InputRootStyles {
            background: None,
            text_color: final_text_color,
            border_color: None,
            hover: interactive(InputInteractionStyles {
                background: alpha(5),
                border_color: None,
                ring_color: None,
            }),
            focus: interactive(InputInteractionStyles {
                background: alpha(10),
                border_color: None,
                ring_color: Some(alpha(20)),
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::{TypographyColor, base_dark_theme};

    use super::*;

    #[test]
    fn error_outlines_with_danger() {
        let theme = base_dark_theme();
        let styles = resolve_input_root_styles(
            &theme,
            ColorValue::Theme(Color::Neutral),
            TypographyColorValue::Theme(TypographyColor::Inherit),
            Variant::Outlined,
            true,
            false,
        );
        assert_eq!(styles.border_color, Some(theme.colors.danger));
        assert_eq!(styles.text_color, theme.typography.colors.primary);
    }

    #[test]
    fn read_only_has_no_hover_or_focus() {
        let theme = base_dark_theme();
        let styles = resolve_input_root_styles(
            &theme,
            ColorValue::Theme(Color::Neutral),
            TypographyColorValue::Theme(TypographyColor::Inherit),
            Variant::Soft,
            false,
            true,
        );
        assert_eq!(styles.hover, None);
        assert_eq!(styles.focus, None);
    }
}
