use gpui::Hsla;
use mutualzz_ui_core::{
    ColorValue, SizeValue, Theme, Variant, darken, lighten, resolve_color, resolve_size, with_alpha,
};

const SMALL_THUMB: f32 = 16.0;
const MEDIUM_THUMB: f32 = 20.0;
const LARGE_THUMB: f32 = 24.0;
const EMPTY_TRACK_DARKEN: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderDimensions {
    pub thumb: f32,
    pub track: f32,
}

pub fn resolve_slider_dimensions(size: SizeValue) -> SliderDimensions {
    let thumb = resolve_size(size, SMALL_THUMB, MEDIUM_THUMB, LARGE_THUMB);
    SliderDimensions {
        thumb,
        track: (thumb / 3.0).round(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderStyles {
    pub empty_track: Hsla,
    pub filled_track: Option<Hsla>,
    pub filled_border: Option<Hsla>,
    pub thumb_background: Hsla,
    pub thumb_border: Option<Hsla>,
}

pub fn resolve_slider_styles(
    theme: &Theme,
    color: ColorValue,
    variant: Variant,
    hovered: bool,
) -> SliderStyles {
    let base = resolve_color(color, theme);
    let alpha = |percent| with_alpha(base, percent);
    let white = theme.colors.common.white;
    let empty_track = darken(theme.colors.neutral, EMPTY_TRACK_DARKEN);
    match variant {
        Variant::Solid => SliderStyles {
            empty_track,
            filled_track: Some(if hovered { alpha(90) } else { base }),
            filled_border: None,
            thumb_background: white,
            thumb_border: Some(if hovered { alpha(90) } else { base }),
        },
        Variant::Outlined => SliderStyles {
            empty_track,
            filled_track: hovered.then(|| alpha(10)),
            filled_border: Some(if hovered { alpha(70) } else { base }),
            thumb_background: white,
            thumb_border: Some(base),
        },
        Variant::Plain => SliderStyles {
            empty_track,
            filled_track: hovered.then(|| alpha(20)),
            filled_border: None,
            thumb_background: alpha(80),
            thumb_border: None,
        },
        Variant::Soft => SliderStyles {
            empty_track,
            filled_track: Some(alpha(if hovered { 20 } else { 10 })),
            filled_border: None,
            thumb_background: lighten(base, if hovered { 0.5 } else { 0.7 }),
            thumb_border: Some(if hovered { alpha(85) } else { base }),
        },
    }
}

pub fn value_for_fraction(fraction: f32, min: f32, max: f32, step: f32) -> f32 {
    let raw = fraction.clamp(0.0, 1.0) * (max - min) + min;
    let stepped = if step > 0.0 {
        (raw / step).round() * step
    } else {
        raw.round()
    };
    ((stepped.clamp(min, max)) * 1_000_000.0).round() / 1_000_000.0
}

pub fn fraction_for_value(value: f32, min: f32, max: f32) -> f32 {
    if max <= min {
        return 0.0;
    }
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::Size;

    use super::*;

    #[test]
    fn medium_slider_matches_ui_web() {
        let dimensions = resolve_slider_dimensions(SizeValue::Size(Size::Md));
        assert_eq!(dimensions.thumb, 20.0);
        assert_eq!(dimensions.track, 7.0);
    }

    #[test]
    fn values_snap_to_the_step() {
        assert_eq!(value_for_fraction(0.33, 0.75, 1.5, 0.05), 1.0);
        assert_eq!(value_for_fraction(-1.0, 0.75, 1.5, 0.05), 0.75);
        assert_eq!(value_for_fraction(2.0, 0.75, 1.5, 0.05), 1.5);
    }
}
