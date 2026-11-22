use gpui::{App, Div, Hsla, MouseButton, ObjectFit, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, Surface, paper};
use mutualzz_ui_core::{ThemeKind, is_light, parse_color};

use crate::components::status_badge::status_badge_cutout;

pub const AVATAR_SIZE_LARGE: f32 = 48.0;

const DEFAULT_AVATAR_ELEVATION: u8 = 5;

pub fn user_avatar(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    cx: &App,
) -> Surface {
    let avatar = user_avatar_without_menu(user, rest, size, animate, cx);
    let Some(user) = user.cloned() else {
        return avatar;
    };
    avatar.on_mouse_down(MouseButton::Right, move |event, window, cx| {
        cx.stop_propagation();
        crate::routes::authenticated::open_user_menu(
            crate::routes::authenticated::UserMenuTarget {
                user: user.clone(),
                inside_dms: false,
                space_member: None,
            },
            event.position,
            window,
            cx,
        );
    })
}

pub fn user_avatar_without_menu(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    cx: &App,
) -> Surface {
    let Some(user) = user else {
        return missing_user_avatar(size, cx);
    };

    let default_avatar_color = user
        .default_avatar
        .as_ref()
        .and_then(|default_avatar| default_avatar.color.as_deref())
        .and_then(parse_color);
    let version = match default_avatar_color {
        Some(color) if is_light(color) => DefaultAvatarVersion::Dark,
        Some(_) => DefaultAvatarVersion::Light,
        None => match cx.theme().kind {
            ThemeKind::Light => DefaultAvatarVersion::Dark,
            ThemeKind::Dark => DefaultAvatarVersion::Light,
        },
    };

    let has_avatar = user.avatar.is_some();
    let variant = match (has_avatar, default_avatar_color) {
        (true, _) => PaperVariant::Plain,
        (false, Some(_)) => PaperVariant::Solid,
        (false, None) => PaperVariant::Elevation,
    };
    let paper = paper(
        PaperProps {
            variant,
            elevation: if has_avatar {
                0
            } else {
                DEFAULT_AVATAR_ELEVATION
            },
            ..PaperProps::default()
        },
        cx,
    );

    let avatar_url = rest.user_avatar_url(user, version, size as u32, animate);

    paper
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .child(
            img(avatar_url)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        )
}

fn missing_user_avatar(size: f32, cx: &App) -> Surface {
    let text_colors = cx.theme().typography.colors;
    paper(
        PaperProps {
            elevation: DEFAULT_AVATAR_ELEVATION,
            ..PaperProps::default()
        },
        cx,
    )
    .flex_none()
    .size(px(size))
    .rounded_full()
    .overflow_hidden()
    .flex()
    .items_center()
    .justify_center()
    .text_color(text_colors.primary)
    .child(
        Icon::new(IconName::User)
            .weight(Weight::Fill)
            .size(px(size / 2.2)),
    )
}

pub struct AvatarBadge<'status> {
    pub status: &'status str,
    pub cut_color: Hsla,
    pub show_offline: bool,
}

pub fn user_avatar_with_badge(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    badge: AvatarBadge,
    cx: &App,
) -> Div {
    with_badge(user_avatar(user, rest, size, animate, cx), size, badge, cx)
}

pub fn user_avatar_with_badge_without_menu(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    badge: AvatarBadge,
    cx: &App,
) -> Div {
    with_badge(
        user_avatar_without_menu(user, rest, size, animate, cx),
        size,
        badge,
        cx,
    )
}

fn with_badge(avatar: Surface, size: f32, badge: AvatarBadge, cx: &App) -> Div {
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(avatar)
        .children(status_badge_cutout(
            badge.status,
            size,
            badge.cut_color,
            badge.show_offline,
            cx,
        ))
}
