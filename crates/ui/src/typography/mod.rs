use gpui::{FontWeight, Styled, px, relative};
use mutualzz_ui_core::TypographyLevel;

const NAME_CLIP_ROOM_EM: f32 = 0.35;

pub trait StyledTypography: Styled + Sized {
    fn typography(self, level: TypographyLevel) -> Self {
        let style = crate::theme_provider::typography_levels()
            .map_or_else(|| level.style(), |levels| levels.get(level));
        let element = self
            .text_size(px(style.font_size))
            .line_height(relative(style.line_height))
            .font_weight(FontWeight(style.font_weight))
            .letter_spacing(gpui::LetterSpacing::Em(style.letter_spacing_em));
        match crate::theme_provider::typography_primary() {
            Some(primary) => element.text_color(primary),
            None => element,
        }
    }

    fn name_clip_room(self, level: TypographyLevel) -> Self {
        let style = crate::theme_provider::typography_levels()
            .map_or_else(|| level.style(), |levels| levels.get(level));
        let room = px(style.font_size * NAME_CLIP_ROOM_EM);
        self.py(room).my(-room)
    }
}

impl<Element: Styled> StyledTypography for Element {}

pub trait StyledNumerals: Styled + Sized {
    fn tabular_numbers(self) -> Self {
        self.font_features(gpui::FontFeatures(std::sync::Arc::new(vec![(
            "tnum".to_owned(),
            1,
        )])))
    }
}

impl<Element: Styled> StyledNumerals for Element {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypographyVariant {
    #[default]
    None,
    Solid,
    Soft,
    Outlined,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographyVariantStyles {
    pub background: Option<gpui::Hsla>,
    pub text_color: gpui::Hsla,
    pub border_color: Option<gpui::Hsla>,
}

const SOFT_BACKGROUND_ALPHA: u8 = 40;

pub fn resolve_typography_variant(
    theme: &mutualzz_ui_core::Theme,
    variant: TypographyVariant,
    color: Option<mutualzz_ui_core::ColorValue>,
) -> TypographyVariantStyles {
    let base = mutualzz_ui_core::resolve_color(
        color.unwrap_or(mutualzz_ui_core::ColorValue::Theme(
            mutualzz_ui_core::Color::Primary,
        )),
        theme,
    );
    match variant {
        TypographyVariant::Solid => TypographyVariantStyles {
            background: Some(base),
            text_color: mutualzz_ui_core::contrast_color(theme, base),
            border_color: None,
        },
        TypographyVariant::Outlined => TypographyVariantStyles {
            background: None,
            text_color: base,
            border_color: Some(base),
        },
        TypographyVariant::Plain => TypographyVariantStyles {
            background: None,
            text_color: base,
            border_color: None,
        },
        TypographyVariant::Soft => TypographyVariantStyles {
            background: Some(mutualzz_ui_core::with_alpha(base, SOFT_BACKGROUND_ALPHA)),
            text_color: base,
            border_color: None,
        },
        TypographyVariant::None => TypographyVariantStyles {
            background: None,
            text_color: if color.is_some() {
                base
            } else {
                theme.typography.colors.primary
            },
            border_color: None,
        },
    }
}
