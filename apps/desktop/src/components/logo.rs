use std::sync::{Arc, LazyLock};

use gpui::{App, Div, Global, Image, ImageFormat, ObjectFit, div, img, prelude::*};
use mutualzz_protocol::ApiTheme;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::Theme;

use crate::stores::theme_store::{build_custom_theme, find_theme};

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
pub struct CurrentIcon {
    theme_id: Option<String>,
    custom_theme: Option<Theme>,
}

impl Global for CurrentIcon {}

fn custom_icon_theme(theme_id: &str, custom_themes: &[ApiTheme]) -> Option<Theme> {
    custom_themes
        .iter()
        .find(|theme| theme.id == theme_id)
        .map(build_custom_theme)
}

pub fn set_current_icon(theme_id: Option<String>, custom_themes: &[ApiTheme], cx: &mut App) {
    if cx.default_global::<CurrentIcon>().theme_id == theme_id {
        return;
    }
    let custom_theme = theme_id
        .as_deref()
        .and_then(|theme_id| custom_icon_theme(theme_id, custom_themes));
    cx.set_global(CurrentIcon {
        theme_id,
        custom_theme,
    });
}

pub fn refresh_custom_icon(custom_themes: &[ApiTheme], cx: &mut App) {
    let current = cx.default_global::<CurrentIcon>();
    current.custom_theme = current
        .theme_id
        .as_deref()
        .and_then(|theme_id| custom_icon_theme(theme_id, custom_themes));
    if current.custom_theme.is_some() {
        cx.defer(|cx| cx.refresh_windows());
    }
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
        .and_then(|icon| {
            let built_in = icon.theme_id.as_deref().and_then(find_theme);
            built_in.or(icon.custom_theme.as_ref())
        })
        .unwrap_or_else(|| cx.theme())
}

pub fn logo(cx: &App) -> Div {
    theme_logo(icon_theme(cx))
}
