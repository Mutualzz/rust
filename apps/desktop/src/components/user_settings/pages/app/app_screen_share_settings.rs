use gpui::{AnyElement, App, prelude::*};
use mutualzz_i18n::t;

use crate::components::user_settings::pages::app::app_desktop_settings::update_store;
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field_owned, settings_toggle_row,
};
use crate::stores::app_store::{AppStore, SCREEN_SHARE_QUALITY_OPTIONS};

pub fn app_screen_share_settings(cx: &App) -> AnyElement {
    let store = cx.global::<AppStore>();
    let include_audio = settings_toggle_row(
        "desktop-screen-share-audio",
        &t("settings:desktop.screenShareIncludeAudio"),
        Some(&t("settings:desktop.screenShareIncludeAudioDescription")),
        store.screen_share_include_audio,
        |checked, window, cx| {
            update_store(window, cx, |store| {
                store.screen_share_include_audio = checked;
                store.save();
            });
        },
        cx,
    )
    .into_any_element();
    let quality = settings_select_field_owned(
        "desktop-screen-share-quality",
        &t("settings:desktop.screenShareQuality"),
        Some(&t("settings:desktop.screenShareQualityDescription")),
        store.screen_share_quality.clone(),
        SCREEN_SHARE_QUALITY_OPTIONS
            .iter()
            .map(|(value, label)| ((*value).to_owned(), t(label).into()))
            .collect(),
        |value, window, cx| {
            update_store(window, cx, |store| {
                store.screen_share_quality = value.to_string();
                store.save();
            });
        },
        cx,
    )
    .into_any_element();
    settings_section("", vec![include_audio, quality], cx).into_any_element()
}
