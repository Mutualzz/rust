use gpui::{AnyElement, App, Window, prelude::*};
use mutualzz_client::RestClient;

use crate::components::user_settings::ToastHandler;
use crate::components::user_settings::active_sessions_settings::active_sessions_settings;
use crate::components::user_settings::settings_field::settings_section;

pub fn user_sessions_settings(
    rest: &RestClient,
    toast: ToastHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let sessions = active_sessions_settings(rest, toast, window, cx);
    settings_section("", vec![sessions], cx).into_any_element()
}
