use gpui::{AnyElement, App, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};

use crate::components::settings::SettingsAction;
use crate::components::settings::settings_card::{card_heading, settings_card};

pub fn user_profile_page_settings(
    on_close_settings: SettingsAction,
    on_customize_profile: SettingsAction,
    cx: &App,
) -> AnyElement {
    settings_card(cx)
        .children(card_heading(
            None,
            Some(t("settings:profile.profilePageDescription").into()),
            cx,
        ))
        .child(
            Button::new(
                "profile-customize",
                t("settings:profile.customizeProfile"),
                ButtonProps::default(),
            )
            .start_decorator(Icon::new(IconName::Palette).weight(Weight::Fill))
            .on_click(move |_event, window, cx| {
                on_close_settings(window, cx);
                on_customize_profile(window, cx);
            }),
        )
        .into_any_element()
}
