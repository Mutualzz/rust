use gpui::Hsla;
use mutualzz_ui_core::{
    ColorValue, SizeValue, Theme, Variant, contrast_color, resolve_color, resolve_size, with_alpha,
};

const SMALL_SIZE: f32 = 32.0;
const MEDIUM_SIZE: f32 = 40.0;
const LARGE_SIZE: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectSize {
    pub min_height: f32,
    pub font_size: f32,
    pub padding_inline: f32,
    pub padding_block: f32,
    pub min_width: f32,
    pub gap: f32,
    pub option_padding_block: f32,
}

pub fn resolve_select_size(size: SizeValue) -> SelectSize {
    let resolved = resolve_size(size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
    SelectSize {
        min_height: resolved,
        font_size: resolved * 0.32,
        padding_inline: resolved * 0.25,
        padding_block: resolved * 0.12,
        min_width: resolved * 3.0,
        gap: resolved * 0.15,
        option_padding_block: resolved * 0.15,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectStyles {
    pub background: Option<Hsla>,
    pub text_color: Hsla,
    pub border_color: Option<Hsla>,
    pub hover_background: Hsla,
    pub hover_border_color: Option<Hsla>,
}

pub fn resolve_select_styles(theme: &Theme, color: ColorValue, variant: Variant) -> SelectStyles {
    let base = resolve_color(color, theme);
    let alpha = |percent| with_alpha(base, percent);
    let text = theme.typography.colors.primary;
    match variant {
        Variant::Solid => SelectStyles {
            background: Some(base),
            text_color: contrast_color(theme, base),
            border_color: None,
            hover_background: alpha(90),
            hover_border_color: None,
        },
        Variant::Outlined => SelectStyles {
            background: None,
            text_color: text,
            border_color: Some(base),
            hover_background: alpha(5),
            hover_border_color: Some(alpha(50)),
        },
        Variant::Soft => SelectStyles {
            background: Some(alpha(10)),
            text_color: text,
            border_color: None,
            hover_background: alpha(15),
            hover_border_color: None,
        },
        Variant::Plain => SelectStyles {
            background: None,
            text_color: text,
            border_color: None,
            hover_background: alpha(5),
            hover_border_color: None,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptionStyles {
    pub background: Option<Hsla>,
    pub text_color: Hsla,
    pub highlight_background: Hsla,
    pub focus_ring: Hsla,
    pub separator: Option<Hsla>,
}

pub fn resolve_option_styles(
    theme: &Theme,
    color: ColorValue,
    variant: Variant,
    selected: bool,
) -> OptionStyles {
    let base = resolve_color(color, theme);
    let alpha = |percent| with_alpha(base, percent);
    let text = theme.typography.colors.primary;
    match variant {
        Variant::Solid => {
            let contrast = contrast_color(theme, base);
            OptionStyles {
                background: Some(if selected { alpha(75) } else { base }),
                text_color: contrast,
                highlight_background: alpha(88),
                focus_ring: contrast,
                separator: None,
            }
        }
        Variant::Outlined => OptionStyles {
            background: selected.then(|| alpha(20)),
            text_color: text,
            highlight_background: alpha(if selected { 28 } else { 12 }),
            focus_ring: base,
            separator: Some(alpha(30)),
        },
        Variant::Soft => OptionStyles {
            background: Some(alpha(if selected { 25 } else { 10 })),
            text_color: text,
            highlight_background: alpha(if selected { 32 } else { 18 }),
            focus_ring: base,
            separator: None,
        },
        Variant::Plain => OptionStyles {
            background: selected.then(|| alpha(20)),
            text_color: text,
            highlight_background: alpha(if selected { 28 } else { 12 }),
            focus_ring: base,
            separator: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::Size;

    use super::*;

    #[test]
    fn medium_select_matches_ui_web() {
        let size = resolve_select_size(SizeValue::Size(Size::Md));
        assert_eq!(size.min_height, 40.0);
        assert!((size.font_size - 12.8).abs() < 0.001);
        assert_eq!(size.padding_inline, 10.0);
        assert_eq!(size.min_width, 120.0);
    }
}
