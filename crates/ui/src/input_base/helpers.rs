use mutualzz_ui_core::{SizeValue, resolve_size};

const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;
const WIDTH_RATIO: f32 = 16.0;
const MIN_HEIGHT_RATIO: f32 = 2.2;
const PADDING_INLINE_RATIO: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputBaseSize {
    pub font_size: f32,
    pub width: Option<f32>,
    pub min_height: f32,
    pub padding_inline: f32,
}

pub fn resolve_input_base_size(size: SizeValue, full_width: bool) -> InputBaseSize {
    let font_size = resolve_size(size, SMALL_FONT_SIZE, MEDIUM_FONT_SIZE, LARGE_FONT_SIZE);
    InputBaseSize {
        font_size,
        width: (!full_width).then_some(font_size * WIDTH_RATIO),
        min_height: font_size * MIN_HEIGHT_RATIO,
        padding_inline: font_size * PADDING_INLINE_RATIO,
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::Size;

    use super::*;

    #[test]
    fn large_input_matches_ui_web_sizes() {
        let size = resolve_input_base_size(SizeValue::Size(Size::Lg), true);
        assert_eq!(size.font_size, 16.0);
        assert!((size.min_height - 35.2).abs() < 0.001);
        assert!((size.padding_inline - 6.4).abs() < 0.001);
        assert_eq!(size.width, None);
    }
}
