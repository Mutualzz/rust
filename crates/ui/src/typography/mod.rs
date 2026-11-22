use gpui::{FontWeight, Styled, px, relative};
use mutualzz_ui_core::TypographyLevel;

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
