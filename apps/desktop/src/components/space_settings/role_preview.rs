use gpui::{AnyElement, App, Div, SharedString, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::roles::RoleDraft;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing};

use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::user::user_avatar::{
    AvatarBadge, user_avatar_with_badge_without_menu, user_avatar_without_menu,
};

const CHAT_AVATAR_SIZE: f32 = 40.0;
const LIST_AVATAR_SIZE: f32 = 32.0;

pub(super) struct RolePreviewProps<'a> {
    pub draft: &'a RoleDraft,
    pub account: &'a User,
    pub status: &'a str,
    pub rest: &'a RestClient,
}

fn truncated() -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
}

fn column(label: SharedString, cx: &App) -> Div {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(label),
        )
}

pub(super) fn role_preview(props: RolePreviewProps, cx: &App) -> AnyElement {
    let RolePreviewProps {
        draft,
        account,
        status,
        rest,
    } = props;
    let color = parse_color(&draft.color);
    let name = || {
        truncated()
            .typography(TypographyLevel::LabelSm)
            .when_some(color, |name, color| name.text_color(color))
            .child(account.display_name().to_owned())
    };
    let group_name = if draft.hoist {
        draft.name.clone()
    } else {
        t("space:roles.preview.online")
    };
    let surface = cx.theme().colors.surface.solid();
    settings_card(cx)
        .children(card_heading(
            Some(t("space:roles.preview.title").into()),
            None,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(6.0))
                .child(
                    column(t("space:roles.preview.chat").into(), cx).child(
                        div()
                            .flex()
                            .flex_row()
                            .min_w_0()
                            .gap(theme_spacing(3.0))
                            .child(user_avatar_without_menu(
                                Some(account),
                                rest,
                                CHAT_AVATAR_SIZE,
                                false,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .gap(theme_spacing(0.5))
                                    .child(name())
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .child(t("space:roles.preview.message")),
                                    ),
                            ),
                    ),
                )
                .child(
                    column(t("space:roles.preview.memberList").into(), cx)
                        .child(
                            truncated()
                                .typography(TypographyLevel::LabelXs)
                                .child(format!("{group_name} - 1")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .min_w_0()
                                .gap(theme_spacing(2.0))
                                .child(user_avatar_with_badge_without_menu(
                                    Some(account),
                                    rest,
                                    LIST_AVATAR_SIZE,
                                    false,
                                    AvatarBadge {
                                        status,
                                        cut_color: surface,
                                        show_offline: false,
                                    },
                                    cx,
                                ))
                                .child(name()),
                        ),
                ),
        )
        .into_any_element()
}
