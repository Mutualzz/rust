use crate::types::{Size, SizeValue};

pub fn resolve_size(size: SizeValue, small: f32, medium: f32, large: f32) -> f32 {
    match size {
        SizeValue::Size(Size::Sm) => small,
        SizeValue::Size(Size::Md) => medium,
        SizeValue::Size(Size::Lg) => large,
        SizeValue::Pixels(pixels) => pixels,
    }
}
