use gpui::Hsla;
use mutualzz_ui_core::{
    Color, ColorValue, SizeValue, Theme, Variant, is_light, negate, resolve_color, resolve_size,
    with_alpha,
};

const SMALL_HEIGHT: f32 = 16.0;
const MEDIUM_HEIGHT: f32 = 20.0;
const LARGE_HEIGHT: f32 = 24.0;
const WIDTH_RATIO: f32 = 1.8;
const PADDING_RATIO: f32 = 0.15;
const MIN_PADDING: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchDimensions {
    pub width: f32,
    pub height: f32,
    pub thumb: f32,
    pub padding: f32,
}

pub fn resolve_switch_dimensions(size: SizeValue) -> SwitchDimensions {
    let height = resolve_size(size, SMALL_HEIGHT, MEDIUM_HEIGHT, LARGE_HEIGHT);
    let width = (height * WIDTH_RATIO).round();
    let padding = (height * PADDING_RATIO).round().max(MIN_PADDING);
    SwitchDimensions {
        width,
        height,
        thumb: height - padding * 2.0,
        padding,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchTrackStyles {
    pub background: Option<Hsla>,
    pub border_color: Option<Hsla>,
    pub hover_background: Hsla,
    pub active_background: Hsla,
    pub thumb_color: Hsla,
}

pub fn resolve_switch_track_styles(
    theme: &Theme,
    color: ColorValue,
    variant: Variant,
    checked: bool,
) -> SwitchTrackStyles {
    let base = resolve_color(
        if checked {
            color
        } else {
            ColorValue::Theme(Color::Neutral)
        },
        theme,
    );
    let alpha = |percent| with_alpha(base, percent);
    let primary_text = theme.typography.colors.primary;
    let thumb_color = if is_light(base) {
        negate(primary_text)
    } else {
        primary_text
    };
    let (background, border_color, hover_background, active_background) = match variant {
        Variant::Solid => (
            Some(if checked { base } else { alpha(35) }),
            Some(base),
            alpha(if checked { 70 } else { 35 }),
            alpha(if checked { 80 } else { 45 }),
        ),
        Variant::Outlined => (checked.then(|| alpha(12)), Some(base), alpha(18), alpha(26)),
        Variant::Soft => (
            Some(alpha(if checked { 45 } else { 22 })),
            None,
            alpha(if checked { 55 } else { 30 }),
            alpha(if checked { 65 } else { 38 }),
        ),
        Variant::Plain => (
            None,
            None,
            alpha(if checked { 22 } else { 14 }),
            alpha(if checked { 30 } else { 20 }),
        ),
    };
    SwitchTrackStyles {
        background,
        border_color,
        hover_background,
        active_background,
        thumb_color,
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::Size;

    use super::*;

    #[test]
    fn medium_switch_matches_ui_web() {
        let dimensions = resolve_switch_dimensions(SizeValue::Size(Size::Md));
        assert_eq!(dimensions.width, 36.0);
        assert_eq!(dimensions.height, 20.0);
        assert_eq!(dimensions.padding, 3.0);
        assert_eq!(dimensions.thumb, 14.0);
    }
}
