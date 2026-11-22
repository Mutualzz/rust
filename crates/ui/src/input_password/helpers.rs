use gpui::Hsla;
use mutualzz_ui_core::{ColorValue, Size, SizeValue, Theme, Variant, lighten, resolve_color};

const SMALL_ICON_SIZE: f32 = 14.0;
const MEDIUM_ICON_SIZE: f32 = 16.0;
const LARGE_ICON_SIZE: f32 = 20.0;
const SOLID_LIGHTEN_RATIO: f32 = 1.0;
const SOFT_LIGHTEN_RATIO: f32 = 0.25;

pub fn resolve_password_icon_color(theme: &Theme, color: ColorValue, variant: Variant) -> Hsla {
    let resolved = resolve_color(color, theme);
    match variant {
        Variant::Outlined | Variant::Plain => resolved,
        Variant::Solid => lighten(resolved, SOLID_LIGHTEN_RATIO),
        Variant::Soft => lighten(resolved, SOFT_LIGHTEN_RATIO),
    }
}

pub fn password_icon_size(size: SizeValue) -> f32 {
    match size {
        SizeValue::Size(Size::Sm) => SMALL_ICON_SIZE,
        SizeValue::Size(Size::Md) => MEDIUM_ICON_SIZE,
        _ => LARGE_ICON_SIZE,
    }
}
