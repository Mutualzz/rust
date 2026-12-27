use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Entity, Hsla, Pixels, SharedString, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{User, VoiceState};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip, icon_slot};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, theme_spacing};

use crate::components::paper::paper;
use crate::components::profile::trigger::{PopoverPlacement, profile_trigger};
use crate::components::user::user_avatar::{
    AvatarCosmetics, user_avatar_with_cosmetics_without_menu,
};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::voice::headphones_off_icon;
use crate::components::voice::member_drag::{
    VoiceMemberDrag, VoiceMemberDragBegin, VoiceMemberOverlay,
};
use crate::routes::authenticated::{MenuSpaceMember, ProfilePopoutOpener};

const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 24.0;
const STATUS_ICON_SIZE: f32 = 14.0;
const SUBTLE_OPACITY: f32 = 0.55;
const SPEAKING_OUTLINE_WIDTH: f32 = 2.0;
const UNSTYLED_NAME_COLOR: u32 = 0x99aab5;
const LIVE_BADGE_RADIUS: f32 = 4.0;
const LIVE_BADGE_LETTER_SPACING: f32 = 0.04;
const OVERLAY_PRIORITY: usize = 5;

#[derive(Debug, Clone)]
pub struct VoiceChannelMember {
    pub state: VoiceState,
    pub user: Option<User>,
    pub display_name: String,
    pub name_style: Option<mutualzz_protocol::DisplayNameStyle>,
    pub role_color: Option<String>,
    pub menu_member: Option<MenuSpaceMember>,
    pub member_avatar: Option<String>,
    pub member_cosmetics: Option<mutualzz_protocol::EquippedCosmetics>,
    pub subtle: bool,
    pub speaking: bool,
    pub video_on: bool,
    pub screen_on: bool,
    pub can_drag: bool,
}

pub struct VoiceMemberRowContext {
    pub rest: RestClient,
    pub on_open_profile: Option<ProfilePopoutOpener>,
    pub hover_state: Entity<Option<String>>,
    pub on_begin_drag: Option<VoiceMemberDragBegin>,
    pub dragging_user_id: Option<String>,
}

fn status_icon(id: String, tooltip: String, icon: AnyElement) -> AnyElement {
    Tooltip::new(
        SharedString::from(id),
        crate::components::tooltip::props(tooltip),
    )
    .child(icon)
    .into_any_element()
}

pub fn voice_minecraft_badge(id: String) -> AnyElement {
    status_icon(
        id,
        t("chat:voice.controls.connectedViaMinecraft"),
        icon_slot(
            STATUS_ICON_SIZE,
            Icon::new(IconName::Cube).weight(Weight::Fill),
        )
        .into_any_element(),
    )
}

pub fn live_badge(cx: &App) -> AnyElement {
    paper(
        PaperProps {
            variant: PaperVariant::Solid,
            color: ColorValue::Theme(Color::Success),
            ..PaperProps::default()
        },
        cx,
    )
    .flex_none()
    .px(theme_spacing(0.75))
    .py(theme_spacing(0.25))
    .rounded(px(LIVE_BADGE_RADIUS))
    .child(
        div()
            .typography(TypographyLevel::LabelXs)
            .letter_spacing(px(
                TypographyLevel::LabelXs.style().font_size * LIVE_BADGE_LETTER_SPACING
            ))
            .child(t("chat:voice.controls.live")),
    )
    .into_any_element()
}

fn member_row_surface(
    member: &VoiceChannelMember,
    hovered: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<mutualzz_ui::Surface> {
    let theme = cx.theme();
    let text_color = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let unstyled: Hsla = gpui::rgb(UNSTYLED_NAME_COLOR).into();
    let state = &member.state;
    let user_id = state.user_id.clone();
    let name_color = if member.subtle {
        unstyled
    } else {
        member
            .role_color
            .as_deref()
            .and_then(mutualzz_ui_core::parse_color)
            .unwrap_or(if hovered { text_color } else { unstyled })
    };
    let name = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("voice-member-name-{user_id}")),
            text: &member.display_name,
            user_id: Some(&user_id),
            style: if member.subtle {
                None
            } else {
                member.name_style.as_ref()
            },
            fallback_color: Some(name_color),
        },
        div,
        window,
        cx,
    );

    let mut status: Vec<AnyElement> = Vec::new();
    if state.is_minecraft() {
        status.push(voice_minecraft_badge(format!("voice-minecraft-{user_id}")));
    }
    if member.screen_on {
        status.push(live_badge(cx));
    }
    if member.video_on {
        status.push(status_icon(
            format!("voice-video-{user_id}"),
            t("chat:voice.controls.video"),
            icon_slot(
                STATUS_ICON_SIZE,
                Icon::new(IconName::VideoCamera)
                    .weight(Weight::Fill)
                    .color(text_color),
            )
            .into_any_element(),
        ));
    }
    if state.self_mute && !state.space_mute {
        status.push(status_icon(
            format!("voice-muted-{user_id}"),
            t("chat:voice.controls.muted"),
            icon_slot(
                STATUS_ICON_SIZE,
                Icon::new(IconName::MicrophoneSlash)
                    .weight(Weight::Fill)
                    .color(text_color),
            )
            .into_any_element(),
        ));
    }
    if state.space_mute {
        status.push(status_icon(
            format!("voice-space-muted-{user_id}"),
            t("chat:voice.controls.spaceMuted"),
            icon_slot(
                STATUS_ICON_SIZE,
                Icon::new(IconName::MicrophoneSlash)
                    .weight(Weight::Fill)
                    .color(danger),
            )
            .into_any_element(),
        ));
    }
    if state.self_deaf {
        status.push(status_icon(
            format!("voice-deafened-{user_id}"),
            t("chat:voice.controls.deafened"),
            headphones_off_icon(STATUS_ICON_SIZE, text_color),
        ));
    }
    if state.space_deaf {
        status.push(status_icon(
            format!("voice-space-deafened-{user_id}"),
            t("chat:voice.controls.spaceDeafened"),
            headphones_off_icon(STATUS_ICON_SIZE, danger),
        ));
    }

    paper(
        PaperProps {
            variant: if hovered {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("voice-member-{user_id}")))
    .w_full()
    .h(px(ROW_HEIGHT))
    .flex_none()
    .flex_row()
    .items_center()
    .justify_between()
    .rounded(px(ROW_RADIUS))
    .px(theme_spacing(1.0))
    .when(member.subtle, |row| row.opacity(SUBTLE_OPACITY))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(1.75))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .rounded_full()
                    .when(member.speaking, |ring| {
                        ring.shadow(vec![gpui::BoxShadow {
                            color: cx.theme().colors.success,
                            offset: gpui::point(px(0.0), px(0.0)),
                            blur_radius: px(0.0),
                            spread_radius: px(SPEAKING_OUTLINE_WIDTH),
                            inset: false,
                        }])
                    })
                    .child(user_avatar_with_cosmetics_without_menu(
                        member.user.as_ref(),
                        rest,
                        AVATAR_SIZE,
                        false,
                        AvatarCosmetics {
                            member: member.member_cosmetics.as_ref(),
                            member_avatar: member.member_avatar.as_deref(),
                            ..AvatarCosmetics::default()
                        },
                        cx,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .typography(TypographyLevel::LabelSm)
                    .name_clip_room(TypographyLevel::LabelSm)
                    .text_color(name_color)
                    .child(name),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.75))
            .children(status),
    )
}

pub fn voice_member_overlay(
    overlay: &VoiceMemberOverlay,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let row = member_row_surface(&overlay.member, true, rest, window, cx);
    gpui::deferred(
        gpui::anchored()
            .position(overlay.bounds.origin)
            .snap_to_window()
            .child(
                div()
                    .id("voice-member-overlay")
                    .w(overlay.bounds.size.width)
                    .child(row),
            ),
    )
    .with_priority(OVERLAY_PRIORITY)
    .into_any_element()
}

pub fn voice_channel_member_row(
    member: &VoiceChannelMember,
    hovered: bool,
    context: &VoiceMemberRowContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let user_id = member.state.user_id.clone();
    let hover_state = context.hover_state.clone();
    let hover_key = format!("voice-{user_id}");
    let dragging = context.dragging_user_id.as_deref() == Some(user_id.as_str());
    let begin_drag = context
        .on_begin_drag
        .clone()
        .filter(|_begin| member.can_drag)
        .zip(member.state.channel_id.clone());
    let row = member_row_surface(member, hovered, &context.rest, window, cx)
        .relative()
        .cursor_pointer()
        .on_hover(move |is_hovered, _window, cx| {
            let is_hovered = *is_hovered;
            let hover_key = hover_key.clone();
            hover_state.update(cx, move |hovered, cx| {
                if is_hovered {
                    *hovered = Some(hover_key);
                } else if hovered.as_deref() == Some(hover_key.as_str()) {
                    *hovered = None;
                }
                cx.notify();
            });
        })
        .when_some(
            member.user.clone().zip(member.menu_member.clone()),
            |row, (menu_user, menu_member)| {
                row.on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    crate::routes::authenticated::open_user_menu(
                        crate::routes::authenticated::UserMenuTarget {
                            user: menu_user.clone(),
                            inside_dms: false,
                            space_member: Some(menu_member.clone()),
                        },
                        event.position,
                        window,
                        cx,
                    );
                })
            },
        )
        .when_some(begin_drag, |row, (on_begin, channel_id)| {
            let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
            let measured = bounds.clone();
            let drag_user_id = user_id.clone();
            row.cursor_grab()
                .on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
                    on_begin(
                        VoiceMemberDrag::new(
                            drag_user_id.clone(),
                            channel_id.clone(),
                            event.position,
                            bounds.get(),
                        ),
                        window,
                        cx,
                    )
                })
                .child(
                    gpui::canvas(
                        move |bounds, _window, _cx| measured.set(bounds),
                        |_bounds, (), _window, _cx| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
        })
        .when(dragging, |row| row.invisible());

    match (context.on_open_profile.clone(), member.user.clone()) {
        (Some(on_open), Some(user)) => {
            let display_name = member.display_name.clone();
            profile_trigger(
                SharedString::from(format!("voice-member-trigger-{user_id}")),
                PopoverPlacement::Right,
                row,
                Rc::new(move |anchor, placement, window, cx| {
                    on_open(
                        user.clone(),
                        Some(display_name.clone()),
                        anchor,
                        placement,
                        window,
                        cx,
                    )
                }),
            )
        }
        _ => row.into_any_element(),
    }
}
