use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use mutualzz_client::{PRIVACY_OPTIONS, PrivacyPreferences, RestClient};
use mutualzz_protocol::{MessagePreferencesPatch, PrivacyPreferencesPatch, User};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::user::user_avatar::user_avatar;
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field, settings_toggle_row,
};

const BLOCKED_AVATAR_SIZE: f32 = 28.0;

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
    pub rest: RestClient,
    pub on_action: PrivacyHandler,
}

fn option_value(value: &str) -> &'static str {
    PRIVACY_OPTIONS
        .iter()
        .find(|(option, _)| *option == value)
        .map_or(PRIVACY_OPTIONS[0].0, |(option, _)| *option)
}

pub fn app_privacy_settings(props: PrivacyProps, cx: &mut App) -> impl IntoElement {
    let PrivacyProps {
        values,
        rest,
        on_action,
    } = props;
    let preferences = values.preferences;

    let who_can_dm_action = on_action.clone();
    let profile_visibility_action = on_action.clone();
    let typing_action = on_action.clone();
    let privacy_rows = vec![
        settings_select_field(
            "privacy-who-can-dm",
            &t("settings:privacy.whoCanDm"),
            Some(&t("settings:privacy.whoCanDmDescription")),
            option_value(&preferences.who_can_dm),
            &PRIVACY_OPTIONS,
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
            &PRIVACY_OPTIONS,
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
    ];

    let blocked_rows: Vec<AnyElement> = if values.blocked.is_empty() {
        vec![
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(t("settings:privacy.blockedUsersEmpty"))
                .into_any_element(),
        ]
    } else {
        values
            .blocked
            .iter()
            .map(|blocked| blocked_row(blocked, &rest, on_action.clone(), cx))
            .collect()
    };

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .child(settings_section(
            &t("settings:privacy.title"),
            privacy_rows,
            cx,
        ))
        .child(settings_section(
            &t("settings:privacy.blockedUsers"),
            blocked_rows,
            cx,
        ))
}

fn blocked_row(
    blocked: &BlockedUser,
    rest: &RestClient,
    on_action: PrivacyHandler,
    cx: &App,
) -> AnyElement {
    let name = blocked
        .user
        .as_ref()
        .map_or(blocked.user_id.clone(), |user| {
            user.display_name().to_owned()
        });
    let user_id = blocked.user_id.clone();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .children(
                    blocked
                        .user
                        .as_ref()
                        .map(|user| user_avatar(Some(user), rest, BLOCKED_AVATAR_SIZE, false, cx)),
                )
                .child(div().typography(TypographyLevel::BodySm).child(name)),
        )
        .child(
            Button::new(
                SharedString::from(format!("unblock-{}", blocked.relationship_id)),
                t("chat:contextMenu.unblock"),
                ButtonProps {
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, _window: &mut Window, cx| {
                on_action(PrivacyAction::Unblock(user_id.clone()), cx);
            }),
        )
        .into_any_element()
}
