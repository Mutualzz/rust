use gpui::{
    App, Div, Hsla, MouseButton, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_protocol::{EquippedCosmetics, User};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, Surface, SurfaceLayers, paper, surface};
use mutualzz_ui_core::{ThemeKind, is_light, parse_color};

use crate::components::cosmetics::cosmetic_decoration::{
    AvatarCosmeticOverrides, DecoratedAvatar, has_decoration,
};
use crate::components::status_badge::status_badge_cutout;

pub const AVATAR_SIZE_LARGE: f32 = 48.0;

const DEFAULT_AVATAR_ELEVATION: i8 = 5;

pub fn user_avatar(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    cx: &App,
) -> Surface {
    with_user_menu(
        user_avatar_without_menu(user, rest, size, animate, cx),
        user,
    )
}

pub fn user_avatar_with_cosmetics(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    cosmetics: AvatarCosmetics,
    cx: &App,
) -> Surface {
    with_user_menu(
        user_avatar_with_cosmetics_without_menu(user, rest, size, animate, cosmetics, cx),
        user,
    )
}

pub fn user_avatar_with_cosmetics_without_menu(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    cosmetics: AvatarCosmetics,
    cx: &App,
) -> Surface {
    avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(animate),
        None,
        cosmetics,
        cx,
    )
}

fn with_user_menu(avatar: Surface, user: Option<&User>) -> Surface {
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
    avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(animate),
        None,
        AvatarCosmetics::default(),
        cx,
    )
}

#[derive(Clone, Copy)]
enum AvatarAnimation {
    Fixed(bool),
    OnHover,
}

#[derive(IntoElement)]
struct HoverAnimatedImage {
    id: SharedString,
    still_url: String,
    animated_url: String,
}

impl RenderOnce for HoverAnimatedImage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| false);
        let show_animated = *hovered.read(cx)
            && self.animated_url != self.still_url
            && crate::components::profile::blocks::image_pixel_size(&self.animated_url, window, cx)
                .is_some();
        let url = if show_animated {
            self.animated_url
        } else {
            self.still_url
        };
        div()
            .id(self.id)
            .flex()
            .size_full()
            .on_hover(move |is_hovered, _window, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *is_hovered;
                    cx.notify();
                });
            })
            .child(
                img(url)
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            )
    }
}

pub fn user_avatar_undecorated(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    member_avatar: Option<&str>,
    cx: &App,
) -> Surface {
    let Some(user) = user else {
        return missing_user_avatar(size, cx);
    };
    undecorated_avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(false),
        member_avatar,
        cx,
    )
}

fn avatar_surface(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animation: AvatarAnimation,
    avatar_hash_override: Option<&str>,
    cosmetics: AvatarCosmetics,
    cx: &App,
) -> Surface {
    let Some(user) = user else {
        return missing_user_avatar(size, cx);
    };
    let avatar_hash_override = avatar_hash_override.or(cosmetics.member_avatar);
    let avatar = undecorated_avatar_surface(user, rest, size, animation, avatar_hash_override, cx);
    decorate(avatar, user, cosmetics, size, rest)
}

fn undecorated_avatar_surface(
    user: &User,
    rest: &RestClient,
    size: f32,
    animation: AvatarAnimation,
    avatar_hash_override: Option<&str>,
    cx: &App,
) -> Surface {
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

    let has_avatar = avatar_hash_override.is_some() || user.avatar.is_some();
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

    let avatar_url = |animated: bool| match avatar_hash_override {
        Some(hash) => rest.profile_image_url(&user.id, hash, animated),
        None => rest.user_avatar_url(user, version, size as u32, animated),
    };
    let image = match animation {
        AvatarAnimation::Fixed(animate) => img(avatar_url(animate))
            .size_full()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        AvatarAnimation::OnHover => HoverAnimatedImage {
            id: format!("hover-avatar-{}", user.id).into(),
            still_url: avatar_url(false),
            animated_url: avatar_url(true),
        }
        .into_any_element(),
    };

    paper
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .child(image)
}

fn decorate(
    avatar: Surface,
    user: &User,
    cosmetics: AvatarCosmetics,
    size: f32,
    rest: &RestClient,
) -> Surface {
    if !has_decoration(Some(user), cosmetics.member, &cosmetics.overrides) {
        return avatar;
    }
    surface(
        div().flex_none().size(px(size)).child(DecoratedAvatar {
            avatar: avatar.into_any_element(),
            user_id: user.id.clone(),
            user_cosmetics: user.equipped_cosmetics.clone(),
            member_cosmetics: cosmetics.member.cloned(),
            overrides: cosmetics.overrides,
            size,
            rest: rest.clone(),
        }),
        SurfaceLayers::default(),
    )
}

#[derive(Clone, Default)]
pub struct AvatarCosmetics<'member> {
    pub member: Option<&'member EquippedCosmetics>,
    pub member_avatar: Option<&'member str>,
    pub overrides: AvatarCosmeticOverrides,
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
    pub member_cosmetics: Option<&'status EquippedCosmetics>,
    pub member_avatar: Option<&'status str>,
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
    let avatar = avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(animate),
        None,
        AvatarCosmetics {
            member: badge.member_cosmetics,
            member_avatar: badge.member_avatar,
            ..AvatarCosmetics::default()
        },
        cx,
    );
    with_badge(with_user_menu(avatar, user), size, badge, cx)
}

pub fn profile_avatar_with_badge(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    avatar_hash_override: Option<&str>,
    badge: AvatarBadge,
    cx: &App,
) -> Div {
    let avatar = avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::OnHover,
        avatar_hash_override,
        AvatarCosmetics {
            member: badge.member_cosmetics,
            member_avatar: badge.member_avatar,
            ..AvatarCosmetics::default()
        },
        cx,
    );
    with_badge(with_user_menu(avatar, user), size, badge, cx)
}

pub fn profile_avatar_with_badge_and_overrides(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    avatar_hash_override: Option<&str>,
    badge: AvatarBadge,
    overrides: AvatarCosmeticOverrides,
    cx: &App,
) -> Div {
    let avatar = avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::OnHover,
        avatar_hash_override,
        AvatarCosmetics {
            member: badge.member_cosmetics,
            member_avatar: badge.member_avatar,
            overrides,
        },
        cx,
    );
    with_badge(avatar, size, badge, cx)
}

pub fn user_avatar_with_badge_and_overrides(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    badge: AvatarBadge,
    overrides: AvatarCosmeticOverrides,
    cx: &App,
) -> Div {
    let avatar = avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(false),
        None,
        AvatarCosmetics {
            member: badge.member_cosmetics,
            member_avatar: badge.member_avatar,
            overrides,
        },
        cx,
    );
    with_badge(avatar, size, badge, cx)
}

pub fn user_avatar_with_badge_without_menu(
    user: Option<&User>,
    rest: &RestClient,
    size: f32,
    animate: bool,
    badge: AvatarBadge,
    cx: &App,
) -> Div {
    let avatar = avatar_surface(
        user,
        rest,
        size,
        AvatarAnimation::Fixed(animate),
        None,
        AvatarCosmetics {
            member: badge.member_cosmetics,
            member_avatar: badge.member_avatar,
            ..AvatarCosmetics::default()
        },
        cx,
    );
    with_badge(avatar, size, badge, cx)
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
