use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Hsla, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{User, VoiceState};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::paper;
use crate::components::profile::trigger::{PopoverPlacement, profile_trigger};
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::voice::headphones_off_icon;
use crate::routes::authenticated::{MenuSpaceMember, ProfilePopoutOpener};

const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 24.0;
const STATUS_ICON_SIZE: f32 = 14.0;
const SUBTLE_OPACITY: f32 = 0.55;
const SPEAKING_OUTLINE_WIDTH: f32 = 2.0;
const UNSTYLED_NAME_COLOR: u32 = 0x99aab5;

#[derive(Debug, Clone)]
pub struct VoiceChannelMember {
    pub state: VoiceState,
    pub user: Option<User>,
    pub display_name: String,
    pub role_color: Option<String>,
    pub menu_member: Option<MenuSpaceMember>,
    pub subtle: bool,
    pub speaking: bool,
}

pub struct VoiceMemberRowContext {
    pub rest: RestClient,
    pub on_open_profile: Option<ProfilePopoutOpener>,
    pub hover_state: Entity<Option<String>>,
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

pub fn voice_channel_member_row(
    member: &VoiceChannelMember,
    hovered: bool,
    context: &VoiceMemberRowContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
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
                member
                    .user
                    .as_ref()
                    .and_then(|user| user.display_name_style.as_ref())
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

    let hover_state = context.hover_state.clone();
    let hover_key = format!("voice-{user_id}");
    let row = paper(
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
    .cursor_pointer()
    .when(member.subtle, |row| row.opacity(SUBTLE_OPACITY))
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
                    .child(user_avatar_without_menu(
                        member.user.as_ref(),
                        &context.rest,
                        AVATAR_SIZE,
                        false,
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
    );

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
