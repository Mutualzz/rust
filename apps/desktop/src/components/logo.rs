use std::sync::{Arc, LazyLock};

use gpui::{App, Div, Global, Image, ImageFormat, ObjectFit, div, img, prelude::*};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::Theme;

use crate::stores::theme_store::find_theme;

pub const BASE_ICON: &[u8] = include_bytes!("../../assets/icons/base/icon.png");
pub const ADAPTIVE_ICON: &[u8] = include_bytes!("../../assets/icons/adaptive/icon.png");

pub static BASE_IMAGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, BASE_ICON.to_vec())));
static ADAPTIVE_IMAGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, ADAPTIVE_ICON.to_vec())));

fn icon_for_theme(theme_id: &str) -> Arc<Image> {
    let is_base = theme_id == "baseDark" || theme_id == "baseLight";
    if is_base {
        BASE_IMAGE.clone()
    } else {
        ADAPTIVE_IMAGE.clone()
    }
}

#[derive(Default)]
pub struct CurrentIcon(pub Option<String>);

impl Global for CurrentIcon {}

pub fn set_current_icon(icon: Option<String>, cx: &mut App) {
    cx.set_global(CurrentIcon(icon));
}

pub fn theme_logo(theme: &Theme) -> Div {
    div()
        .flex()
        .rounded_full()
        .overflow_hidden()
        .bg(theme.colors.primary)
        .child(
            img(icon_for_theme(&theme.id))
                .rounded_full()
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
}

pub fn icon_theme(cx: &App) -> &Theme {
    cx.try_global::<CurrentIcon>()
        .and_then(|icon| icon.0.as_deref())
        .and_then(find_theme)
        .unwrap_or_else(|| cx.theme())
}

pub fn logo(cx: &App) -> Div {
    theme_logo(icon_theme(cx))
}
