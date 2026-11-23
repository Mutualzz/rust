use gpui::{Pixels, px};
use mutualzz_ui_core::{Color, ColorValue, Shape, ShapeValue, Size, SizeValue, Variant};

use crate::button::ButtonColor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconButtonProps {
    pub variant: Variant,
    pub color: ButtonColor,
    pub text_color: Option<ColorValue>,
    pub size: SizeValue,
    pub shape: ShapeValue,
    pub padding: Pixels,
    pub disabled: bool,
    pub selected: bool,
    pub loading: bool,
}

impl Default for IconButtonProps {
    fn default() -> Self {
        Self {
            variant: Variant::Solid,
            color: ButtonColor::from(Color::Primary),
            text_color: None,
            size: SizeValue::Size(Size::Md),
            shape: ShapeValue::Shape(Shape::Circle),
            padding: px(4.0),
            disabled: false,
            selected: false,
            loading: false,
        }
    }
}
