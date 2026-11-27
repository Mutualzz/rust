use mutualzz_ui_core::{
    Color, ColorValue, PaperVariant, SurfaceRole, TypographyColor, TypographyColorValue,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: PaperVariant,
    pub elevation: i8,
    pub surface_role: Option<SurfaceRole>,
}

impl Default for PaperProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            text_color: TypographyColorValue::Theme(TypographyColor::Inherit),
            variant: PaperVariant::Elevation,
            elevation: 0,
            surface_role: None,
        }
    }
}
