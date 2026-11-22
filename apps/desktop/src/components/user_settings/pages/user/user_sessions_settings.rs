use gpui::{App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui_core::theme_spacing;

use crate::components::user_settings::ToastHandler;
use crate::components::user_settings::active_sessions_settings::active_sessions_settings;
use crate::components::user_settings::settings_field::settings_section_described;

pub fn user_sessions_settings(
    rest: &RestClient,
    toast: ToastHandler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let sessions = active_sessions_settings(rest, toast, window, cx);
    div()
        .flex()
        .flex_col()
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .mx(theme_spacing(20.0))
        .child(settings_section_described(
            "",
            Some(&t("settings:account.activeSessionsDescription")),
            vec![sessions],
            cx,
        ))
}
