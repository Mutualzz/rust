use gpui::{AnyElement, App, MouseButton, ObjectFit, SharedString, Window, div, prelude::*, px};
use mutualzz_client::voice::CallTileKind;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant};
use mutualzz_ui_core::Color;

use super::call_screen_share::call_screen_share;
use super::call_tile_controls::call_tile_controls;
use super::call_tile_name::call_tile_name;
use super::{CallStageData, CallTileData};
use crate::components::call::ringing_avatar::{RingingAvatarProps, ringing_avatar};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{
    AvatarCosmetics, user_avatar_with_cosmetics_without_menu,
};
use crate::components::voice::video_view::{VideoViewProps, video_view};

pub const TILE_RADIUS: f32 = 12.0;
const MIN_AVATAR_SIZE: f32 = 32.0;
const MAX_AVATAR_SIZE: f32 = 160.0;
const AVATAR_STEP: f32 = 16.0;
const AVATAR_HEIGHT_RATIO: f32 = 0.36;
const SPEAKING_RING: f32 = 3.0;
const CONNECTING_OPACITY: f32 = 0.55;
const SPEAKING_RING_FADE: std::time::Duration = std::time::Duration::from_millis(120);

pub fn avatar_size_for(tile_height: f32) -> f32 {
    let steps = (tile_height * AVATAR_HEIGHT_RATIO / AVATAR_STEP).round();
    (steps * AVATAR_STEP).clamp(MIN_AVATAR_SIZE, MAX_AVATAR_SIZE)
}

#[derive(Debug, Clone, Copy)]
pub struct CallTileLayout {
    width: f32,
    height: f32,
    compact: bool,
    active: bool,
}

impl CallTileLayout {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            compact: false,
            active: false,
        }
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

fn participant_content(
    data: &CallStageData,
    tile: &CallTileData,
    avatar_size: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(feed) = tile.camera_feed.clone() else {
        return div()
            .flex_none()
            .when(tile.connecting, |avatar| avatar.opacity(CONNECTING_OPACITY))
            .child(user_avatar_with_cosmetics_without_menu(
                tile.user.as_ref(),
                &data.rest,
                avatar_size,
                false,
                AvatarCosmetics {
                    member: tile.member_cosmetics.as_ref(),
                    member_avatar: tile.member_avatar.as_deref(),
                    ..AvatarCosmetics::default()
                },
                cx,
            ))
            .into_any_element();
    };
    div()
        .flex()
        .size_full()
        .rounded(px(TILE_RADIUS))
        .bg(gpui::black())
        .child(video_view(
            VideoViewProps {
                id: SharedString::from(format!("call-camera-{}", tile.tile.user_id)).into(),
                feed: Some(feed),
                object_fit: if data.is_focused(&tile.tile) {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                },
                mirrored: tile.is_self,
                tagged_orientation: tile.camera_orientation,
                mobile_client: tile.mobile_client,
                radius: px(TILE_RADIUS),
            },
            window,
            cx,
        ))
        .into_any_element()
}

pub fn call_tile(
    data: &CallStageData,
    tile: &CallTileData,
    layout: CallTileLayout,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = tile.tile.key();
    let group = SharedString::from(format!("call-tile-{key}"));
    let success = cx.theme().colors.success;
    let avatar_size = avatar_size_for(layout.height);
    let can_focus = data.can_focus(&tile.tile);

    let content = match tile.tile.kind {
        CallTileKind::Participant => participant_content(data, tile, avatar_size, window, cx),
        CallTileKind::Screen => call_screen_share(data, tile, avatar_size / 2.0, window, cx),
        CallTileKind::Ringing | CallTileKind::Caller => ringing_avatar(
            RingingAvatarProps {
                id: SharedString::from(format!("call-ringing-{key}")),
                user: tile.user.as_ref(),
                size: avatar_size,
                pulsing: true,
                dimmed: Some(tile.tile.kind == CallTileKind::Ringing),
            },
            &data.rest,
            window,
            cx,
        )
        .into_any_element(),
    };
    let controls = (can_focus && !layout.compact)
        .then(|| call_tile_controls(data, tile, group.clone(), layout.active, window, cx));
    let name = call_tile_name(tile, window, cx);
    let menu_target = tile.menu_target.clone();
    let click_chat = data.chat.clone();
    let click_channel = data.channel_id.clone();
    let click_tile = tile.tile.clone();

    paper(
        PaperProps {
            variant: PaperVariant::Solid,
            color: tile.accent.map_or(Color::Neutral.into(), Into::into),
            ..paper::default_props()
        },
        cx,
    )
    .id(group.clone())
    .group(group)
    .relative()
    .flex_none()
    .items_center()
    .justify_center()
    .w(px(layout.width))
    .h(px(layout.height))
    .rounded(px(TILE_RADIUS))
    .overflow_hidden()
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .when(can_focus, |paper| {
        paper.cursor_pointer().on_click(move |_event, _window, cx| {
            let _ = click_chat.update(cx, |chat, cx| {
                chat.toggle_call_focus(&click_channel, click_tile.clone(), cx)
            });
        })
    })
    .when_some(menu_target, |paper, target| {
        paper.on_mouse_down(MouseButton::Right, move |event, window, cx| {
            crate::routes::authenticated::open_user_menu(
                target.clone(),
                event.position,
                window,
                cx,
            );
        })
    })
    .child(content)
    .child(
        div()
            .id(SharedString::from(format!("call-tile-ring-{key}")))
            .absolute()
            .inset_0()
            .rounded(px(TILE_RADIUS))
            .border(px(SPEAKING_RING))
            .border_color(if tile.speaking {
                success
            } else {
                success.opacity(0.0)
            })
            .transition_properties(
                &[gpui::TransitionProperty::BorderColor],
                SPEAKING_RING_FADE,
                gpui::css_ease,
            ),
    )
    .child(name)
    .children(controls)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatars_follow_the_tile_height() {
        assert_eq!(avatar_size_for(90.0), 32.0);
        assert_eq!(avatar_size_for(400.0), 144.0);
        assert_eq!(avatar_size_for(900.0), 160.0);
        assert_eq!(avatar_size_for(20.0), 32.0);
    }
}
