use gpui::{AnyElement, App, ObjectFit, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::VoiceConnectionStatus;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonColor, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use super::call_tile::TILE_RADIUS;
use super::{CallScreen, CallStageData, CallTileData, chat_click};
use crate::components::voice::video_view::{VideoViewProps, video_view};
use crate::routes::authenticated::WatchSource;

pub fn call_screen_share(
    data: &CallStageData,
    tile: &CallTileData,
    icon_size: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let user_id = tile.tile.user_id.clone();
    if let Some(CallScreen::Showing(feed)) = &tile.screen {
        return div()
            .flex()
            .size_full()
            .rounded(px(TILE_RADIUS))
            .bg(gpui::black())
            .child(video_view(
                VideoViewProps {
                    id: SharedString::from(format!("call-screen-{user_id}")).into(),
                    feed: Some(feed.clone()),
                    object_fit: ObjectFit::Contain,
                    mirrored: false,
                    tagged_orientation: None,
                    mobile_client: false,
                    radius: px(TILE_RADIUS),
                },
                window,
                cx,
            ))
            .into_any_element();
    }

    let action = if tile.is_self {
        div()
            .typography(TypographyLevel::BodySm)
            .text_center()
            .child(t("chat:voice.startingScreenShare"))
            .into_any_element()
    } else {
        let joining = matches!(tile.screen, Some(CallScreen::Available { joining: true }));
        let connected = data
            .controls
            .as_ref()
            .is_some_and(|controls| controls.status == VoiceConnectionStatus::Connected);
        let channel_id = data.channel_id.clone();
        Button::new(
            SharedString::from(format!("call-watch-{user_id}")),
            t("chat:voice.watchStream"),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                color: ButtonColor::from(Color::Success),
                disabled: joining || !connected,
                ..crate::components::button::default_props()
            },
        )
        .aria_label(format!(
            "{}: {}",
            t("chat:voice.watchStream"),
            tile.display_name
        ))
        .on_click(chat_click(&data.chat, move |chat, _window, cx| {
            chat.watch_screen_share(&user_id, WatchSource::CallStage(channel_id.clone()), cx)
        }))
        .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(theme_spacing(1.5))
        .p(theme_spacing(1.0))
        .child(
            Icon::new(IconName::Desktop)
                .weight(Weight::Fill)
                .size(px(icon_size)),
        )
        .child(action)
        .into_any_element()
}
