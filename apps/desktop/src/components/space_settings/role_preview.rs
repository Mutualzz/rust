use gpui::{
    AnyElement, App, Div, ImageSource, ObjectFit, SharedString, StyledImage, Window, div, img,
    prelude::*, px,
};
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
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};

const CHAT_AVATAR_SIZE: f32 = 40.0;
const LIST_AVATAR_SIZE: f32 = 32.0;

pub(super) struct RolePreviewProps<'a> {
    pub draft: &'a RoleDraft,
    pub account: &'a User,
    pub status: &'a str,
    pub rest: &'a RestClient,
    pub icon_preview: Option<ImageSource>,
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

fn preview_name(
    id: &str,
    draft: &RoleDraft,
    account: &User,
    icon_preview: Option<ImageSource>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let color = parse_color(&draft.color);
    let style = draft.name_style();
    let label = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("role-preview-name-{id}")),
            text: account.display_name(),
            user_id: Some(&account.id),
            style: Some(&style),
            fallback_color: color,
        },
        div,
        window,
        cx,
    );
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .gap(theme_spacing(0.75))
        .child(
            truncated()
                .typography(TypographyLevel::LabelSm)
                .name_clip_room(TypographyLevel::LabelSm)
                .when_some(color, |name, color| name.text_color(color))
                .child(label),
        )
        .children(icon_preview.map(|source| {
            img(source)
                .id("role-preview-icon")
                .flex_none()
                .size(px(TypographyLevel::LabelSm.style().font_size * 1.25))
                .object_fit(ObjectFit::Contain)
        }))
        .into_any_element()
}

pub(super) fn role_preview(
    props: RolePreviewProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let RolePreviewProps {
        draft,
        account,
        status,
        rest,
        icon_preview,
    } = props;
    let chat_name = preview_name("chat", draft, account, icon_preview.clone(), window, cx);
    let list_name = preview_name("list", draft, account, icon_preview, window, cx);
    let primary_text = cx.theme().typography.colors.primary;
    let group_name = if draft.hoist {
        crate::components::role::role_name::role_name(
            crate::components::role::role_name::RoleNameProps {
                id: "role-preview-group-name".into(),
                name: &draft.name,
                text_color: primary_text,
                level: Some(TypographyLevel::LabelXs),
                name_style: None,
                prefix: None,
                font_scale: 1.0,
                font_weight: None,
            },
            window,
            cx,
        )
    } else {
        t("space:roles.preview.online").into_any_element()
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
                                    .child(chat_name)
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
                                .flex()
                                .flex_row()
                                .items_center()
                                .typography(TypographyLevel::LabelXs)
                                .child(group_name)
                                .child(" - 1"),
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
                                        member_cosmetics: None,
                                        member_avatar: None,
                                        status,
                                        cut_color: surface,
                                        show_offline: false,
                                    },
                                    cx,
                                ))
                                .child(list_name),
                        ),
                ),
        )
        .into_any_element()
}
