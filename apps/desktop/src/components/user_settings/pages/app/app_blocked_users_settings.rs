use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::user::user_avatar::user_avatar;
use crate::components::user_settings::pages::app::app_privacy_settings::{
    BlockedUser, PrivacyAction, PrivacyHandler,
};
use crate::components::user_settings::settings_field::settings_section;

const BLOCKED_AVATAR_SIZE: f32 = 28.0;

pub fn app_blocked_users_settings(
    blocked: &[BlockedUser],
    rest: &RestClient,
    on_action: PrivacyHandler,
    cx: &App,
) -> AnyElement {
    let rows: Vec<AnyElement> = if blocked.is_empty() {
        vec![
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(t("settings:privacy.blockedUsersEmpty"))
                .into_any_element(),
        ]
    } else {
        blocked
            .iter()
            .map(|blocked| blocked_row(blocked, rest, on_action.clone(), cx))
            .collect()
    };
    settings_section("", rows, cx).into_any_element()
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
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window: &mut Window, cx| {
                on_action(PrivacyAction::Unblock(user_id.clone()), cx);
            }),
        )
        .into_any_element()
}
