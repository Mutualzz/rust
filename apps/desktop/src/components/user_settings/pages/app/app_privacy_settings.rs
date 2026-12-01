use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, prelude::*};
use mutualzz_client::{PRIVACY_OPTIONS, PrivacyPreferences};
use mutualzz_protocol::{MessagePreferencesPatch, PrivacyPreferencesPatch, User};

use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceAction, AppearanceHandler, appearance_toggle,
};
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field, settings_toggle_row,
};

pub enum PrivacyAction {
    Patch(PrivacyPreferencesPatch),
    PatchMessages(MessagePreferencesPatch),
    Unblock(String),
}

pub type PrivacyHandler = Rc<dyn Fn(PrivacyAction, &mut App)>;

#[derive(Clone)]
pub struct BlockedUser {
    pub relationship_id: String,
    pub user_id: String,
    pub user: Option<User>,
}

#[derive(Clone)]
pub struct PrivacyValues {
    pub preferences: PrivacyPreferences,
    pub send_typing_indicators: bool,
    pub blocked: Vec<BlockedUser>,
}

pub struct PrivacyProps {
    pub values: PrivacyValues,
    pub dont_show_link_warning: bool,
    pub on_action: PrivacyHandler,
    pub on_appearance_action: AppearanceHandler,
}

pub(crate) fn option_value(value: &str) -> &'static str {
    PRIVACY_OPTIONS
        .iter()
        .find(|(option, _label_key)| *option == value)
        .map_or(PRIVACY_OPTIONS[0].0, |(option, _label_key)| *option)
}

pub(crate) fn option_labels() -> Vec<(&'static str, String)> {
    PRIVACY_OPTIONS
        .iter()
        .map(|(value, label_key)| (*value, t(label_key)))
        .collect()
}

pub fn app_privacy_settings(props: PrivacyProps, cx: &App) -> AnyElement {
    let PrivacyProps {
        values,
        dont_show_link_warning,
        on_action,
        on_appearance_action,
    } = props;
    let preferences = values.preferences;
    let labels = option_labels();
    let options: Vec<(&str, &str)> = labels
        .iter()
        .map(|(value, label)| (*value, label.as_str()))
        .collect();

    let who_can_dm_action = on_action.clone();
    let profile_visibility_action = on_action.clone();
    let typing_action = on_action.clone();
    let privacy_rows = vec![
        settings_select_field(
            "privacy-who-can-dm",
            &t("settings:privacy.whoCanDm"),
            Some(&t("settings:privacy.whoCanDmDescription")),
            option_value(&preferences.who_can_dm),
            &options,
            move |value, _window, cx| {
                who_can_dm_action(
                    PrivacyAction::Patch(PrivacyPreferencesPatch {
                        who_can_dm: Some(value.to_string()),
                        ..PrivacyPreferencesPatch::default()
                    }),
                    cx,
                );
            },
            cx,
        )
        .into_any_element(),
        settings_select_field(
            "privacy-profile-visibility",
            &t("settings:privacy.profileVisibility"),
            Some(&t("settings:privacy.profileVisibilityDescription")),
            option_value(&preferences.profile_visibility),
            &options,
            move |value, _window, cx| {
                profile_visibility_action(
                    PrivacyAction::Patch(PrivacyPreferencesPatch {
                        profile_visibility: Some(value.to_string()),
                        ..PrivacyPreferencesPatch::default()
                    }),
                    cx,
                );
            },
            cx,
        )
        .into_any_element(),
        settings_toggle_row(
            "privacy-send-typing-indicators",
            &t("settings:textAndChat.sendTypingIndicators"),
            Some(&t("settings:textAndChat.sendTypingIndicatorsDescription")),
            values.send_typing_indicators,
            move |checked, _window, cx| {
                typing_action(
                    PrivacyAction::PatchMessages(MessagePreferencesPatch {
                        send_typing_indicators: Some(checked),
                        ..MessagePreferencesPatch::default()
                    }),
                    cx,
                );
            },
            cx,
        )
        .into_any_element(),
        appearance_toggle(
            "dont-show-link-warning",
            "settings:privacy.dontShowLinkWarning",
            Some("settings:privacy.dontShowLinkWarningDescription"),
            dont_show_link_warning,
            AppearanceAction::SetDontShowLinkWarning,
            &on_appearance_action,
            cx,
        ),
    ];
    settings_section("", privacy_rows, cx).into_any_element()
}
