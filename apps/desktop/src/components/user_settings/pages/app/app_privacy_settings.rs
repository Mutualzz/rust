use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::{PRIVACY_OPTIONS, PrivacyPreferences};
use mutualzz_protocol::{MessagePreferencesPatch, PrivacyPreferencesPatch, User};
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};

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
    SetNsfw(bool),
    CloseNsfwConfirm,
    StartAgeVerification,
    CheckAgeVerification,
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
    pub nsfw_enabled: bool,
    pub age_verification_pending: bool,
    pub age_verification_checking: bool,
    pub nsfw_confirm: Option<bool>,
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

fn nsfw_section(values: &PrivacyValues, on_action: &PrivacyHandler, cx: &App) -> AnyElement {
    let toggle_action = on_action.clone();
    let mut rows = vec![
        settings_toggle_row(
            "privacy-nsfw",
            &t("settings:privacy.nsfw"),
            Some(&t("settings:privacy.nsfwDescription")),
            values.nsfw_enabled,
            move |checked, _window, cx| toggle_action(PrivacyAction::SetNsfw(checked), cx),
            cx,
        )
        .into_any_element(),
    ];
    if values.age_verification_pending {
        let check_action = on_action.clone();
        rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .child(t("settings:privacy.nsfwVerifying")),
                )
                .child(
                    Button::new(
                        "privacy-nsfw-check-again",
                        t("settings:privacy.nsfwCheckAgain"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Sm),
                            loading: values.age_verification_checking,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        check_action(PrivacyAction::CheckAgeVerification, cx)
                    }),
                )
                .into_any_element(),
        );
    }
    settings_section("", rows, cx).into_any_element()
}

fn nsfw_confirm(
    pending: bool,
    on_action: &PrivacyHandler,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let close_action = on_action.clone();
    let confirm_action = on_action.clone();
    confirm_dialog(
        ConfirmDialogProps {
            id: "nsfw-verification",
            title: t("settings:privacy.nsfwConfirmTitle").into(),
            body: t("settings:privacy.nsfwConfirmBody").into(),
            confirm_label: t("settings:privacy.nsfwConfirmStart").into(),
            cancel_label: t("common:cancel").into(),
            pending,
            body_opacity: 1.0,
            confirm_color: mutualzz_ui_core::Color::Primary,
            confirm_loading: true,
            on_close: Rc::new(move |_window, cx| close_action(PrivacyAction::CloseNsfwConfirm, cx)),
            on_confirm: Rc::new(move |_window, cx| {
                confirm_action(PrivacyAction::StartAgeVerification, cx)
            }),
        },
        window,
        cx,
    )
    .into_any_element()
}

pub fn app_privacy_settings(props: PrivacyProps, window: &Window, cx: &App) -> AnyElement {
    let PrivacyProps {
        values,
        dont_show_link_warning,
        on_action,
        on_appearance_action,
    } = props;
    let nsfw = nsfw_section(&values, &on_action, cx);
    let confirm = values
        .nsfw_confirm
        .map(|pending| nsfw_confirm(pending, &on_action, window, cx));
    let preferences = values.preferences;
    let labels = option_labels();
    let options: Vec<(&str, &str)> = labels
        .iter()
        .map(|(value, label)| (*value, label.as_str()))
        .collect();

    let who_can_dm_action = on_action.clone();
    let profile_visibility_action = on_action.clone();
    let typing_action = on_action.clone();
    let insights_action = on_action.clone();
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
            "privacy-share-space-insights",
            &t("settings:privacy.shareSpaceInsights"),
            Some(&t("settings:privacy.shareSpaceInsightsDescription")),
            preferences.share_space_insights,
            move |checked, _window, cx| {
                insights_action(
                    PrivacyAction::Patch(PrivacyPreferencesPatch {
                        share_space_insights: Some(checked),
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
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .child(nsfw)
        .child(settings_section("", privacy_rows, cx))
        .children(confirm)
        .into_any_element()
}
