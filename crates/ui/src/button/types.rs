use gpui::Hsla;
use mutualzz_ui_core::{Color, ThemeVarColor};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ButtonColor {
    Theme(ThemeVarColor),
    Custom(Hsla),
}

impl From<Color> for ButtonColor {
    fn from(color: Color) -> Self {
        Self::Theme(ThemeVarColor::Color(color))
    }
}

impl From<ThemeVarColor> for ButtonColor {
    fn from(color: ThemeVarColor) -> Self {
        Self::Theme(color)
    }
}

impl From<Hsla> for ButtonColor {
    fn from(color: Hsla) -> Self {
        Self::Custom(color)
    }
}
