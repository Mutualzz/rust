use gpui::Hsla;

use mutualzz_ui_core::{ColorLike, GradientStop, LinearGradient};

use crate::types::ThemePlatform;

pub fn build_gradient_background(
    stops: &'static [GradientStop],
    final_stop: Hsla,
    platform: ThemePlatform,
) -> ColorLike {
    let angle_degrees = match platform {
        ThemePlatform::Mobile => 180.0,
        ThemePlatform::Desktop => 90.0,
    };
    ColorLike::LinearGradient(LinearGradient {
        angle_degrees,
        stops,
        final_stop,
    })
}
