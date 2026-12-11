use gpui::{AnyElement, App, Hsla, SharedString, Window, div, prelude::*, px, relative};
use mutualzz_client::RestClient;
use mutualzz_protocol::{EquippedCosmetics, Role, User};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{parse_css_color, theme_spacing};

use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};

const MENTION_RADIUS: f32 = 4.0;
const MENTION_BACKGROUND_ALPHA: f32 = 0x22 as f32 / 255.0;
const MENTION_HOVER_ALPHA: f32 = 0x66 as f32 / 255.0;
const AVATAR_SIZE: f32 = 16.0;

fn with_hex_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..color }
}

pub fn user_mention(
    id: SharedString,
    user: &User,
    name: &str,
    member_cosmetics: Option<&EquippedCosmetics>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let info = cx.theme().colors.info;
    let hover_background = with_hex_alpha(info, MENTION_HOVER_ALPHA);
    let name_element = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("{id}-name")),
            text: name,
            user_id: Some(&user.id),
            style: user.display_name_style.as_ref(),
            fallback_color: None,
        },
        div,
        window,
        cx,
    );
    div()
        .id(SharedString::from(format!("user-mention-{}", user.id)))
        .user_select_none()
        .on_mouse_down(gpui::MouseButton::Right, {
            let menu_user = user.clone();
            move |event, window, cx| {
                cx.stop_propagation();
                crate::routes::authenticated::open_user_menu(
                    crate::routes::authenticated::UserMenuTarget {
                        user: menu_user.clone(),
                        inside_dms: false,
                        space_member: None,
                    },
                    event.position,
                    window,
                    cx,
                );
            }
        })
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .px(theme_spacing(0.5))
        .rounded(px(MENTION_RADIUS))
        .overflow_hidden()
        .cursor_pointer()
        .bg(with_hex_alpha(info, MENTION_BACKGROUND_ALPHA))
        .hover(move |mention| mention.bg(hover_background))
        .child(user_avatar_with_cosmetics(
            Some(user),
            rest,
            AVATAR_SIZE,
            false,
            AvatarCosmetics {
                member: member_cosmetics,
                ..AvatarCosmetics::default()
            },
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .line_height(relative(1.0))
                .hover(|name| name.underline())
                .child("@")
                .child(name_element),
        )
        .into_any_element()
}

pub fn default_mention(mention_id: &str, cx: &App) -> AnyElement {
    let info = cx.theme().colors.info;
    div()
        .user_select_none()
        .flex()
        .flex_none()
        .items_center()
        .px(theme_spacing(1.25))
        .rounded(px(MENTION_RADIUS))
        .overflow_hidden()
        .bg(with_hex_alpha(info, MENTION_BACKGROUND_ALPHA))
        .child(
            div()
                .line_height(relative(1.0))
                .text_color(info)
                .child(format!("@{mention_id}")),
        )
        .into_any_element()
}

pub fn role_mention(role: &Role, cx: &App) -> AnyElement {
    let role_color = role.color.as_deref().and_then(parse_css_color);
    let text_color = role_color.unwrap_or(cx.theme().typography.colors.primary);
    div()
        .id(SharedString::from(format!("role-mention-{}", role.id)))
        .user_select_none()
        .flex()
        .flex_none()
        .items_center()
        .px(theme_spacing(1.25))
        .rounded(px(MENTION_RADIUS))
        .overflow_hidden()
        .when_some(role_color, |mention, color| {
            let hover_background = with_hex_alpha(color, MENTION_HOVER_ALPHA);
            mention
                .bg(with_hex_alpha(color, MENTION_BACKGROUND_ALPHA))
                .hover(move |mention| mention.bg(hover_background))
        })
        .child(
            div()
                .line_height(relative(1.0))
                .text_color(text_color)
                .child(
                    crate::components::role::role_name::RoleName::new(
                        format!("role-mention-name-{}", role.id),
                        role.name.clone(),
                        text_color,
                    )
                    .prefix("@"),
                ),
        )
        .into_any_element()
}
