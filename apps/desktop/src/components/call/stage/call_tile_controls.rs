use gpui::{AnyElement, App, ClickEvent, MouseButton, SharedString, Window, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{IconButton, IconButtonProps, PaperProps, PaperVariant, Tooltip};
use mutualzz_ui_core::{Size, SizeValue, theme_spacing};

use super::call_stream_volume::call_stream_volume;
use super::call_tile_name::{OVERLAY_INSET, OVERLAY_RADIUS};
use super::stage_view::CONTROLS_FADE;
use super::{CallScreen, CallStageData, CallTileData, chat_click};
use crate::components::icon_button;
use crate::components::paper::{self, embossed, paper};

pub fn tile_button(
    id: String,
    label: String,
    icon: Icon,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(&label),
    )
    .child(
        IconButton::new(
            SharedString::from(id),
            icon,
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(label)
        .on_click(on_click),
    )
    .into_any_element()
}

pub fn tile_controls_panel(
    id: String,
    group: SharedString,
    active: bool,
    buttons: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = window.use_keyed_state(
        SharedString::from(format!("{id}-focus")),
        cx,
        |_window, cx| cx.focus_handle(),
    );
    let focus_handle = focus.read(cx).clone();
    let keyboard_inside =
        window.last_input_was_keyboard() && focus_handle.contains_focused(window, cx);
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(id))
    .track_focus(&focus_handle)
    .absolute()
    .top(px(OVERLAY_INSET))
    .right(px(OVERLAY_INSET))
    .flex_row()
    .items_center()
    .gap(theme_spacing(0.5))
    .p(theme_spacing(0.5))
    .rounded(px(OVERLAY_RADIUS))
    .cursor_default()
    .opacity(if keyboard_inside { 1.0 } else { 0.0 })
    .hover(|style| style.opacity(1.0))
    .when(active, |panel| {
        panel.group_hover(group, |style| style.opacity(1.0))
    })
    .transition_properties(
        &[gpui::TransitionProperty::Opacity],
        CONTROLS_FADE,
        gpui::css_ease,
    )
    .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
        cx.stop_propagation()
    })
    .children(buttons)
    .into_any_element()
}

pub fn call_tile_controls(
    data: &CallStageData,
    tile: &CallTileData,
    group: SharedString,
    active: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = tile.tile.key();
    let focused = data.is_focused(&tile.tile);
    let watching = !tile.is_self && matches!(tile.screen, Some(CallScreen::Showing(_)));
    let user_id = tile.tile.user_id.clone();
    let mut buttons: Vec<AnyElement> = Vec::new();

    if watching && tile.has_stream_audio {
        buttons.push(call_stream_volume(&user_id, &data.chat, window, cx));
    }
    if watching {
        buttons.push(tile_button(
            format!("call-stop-watching-{key}"),
            t("chat:voice.stopWatching"),
            Icon::new(IconName::EyeSlash).weight(Weight::Fill),
            chat_click(&data.chat, move |chat, _window, cx| {
                if focused {
                    chat.clear_call_focus(cx);
                }
                chat.stop_watching_screen_share(&user_id, cx);
            }),
            cx,
        ));
    }
    if focused && data.tiles.len() > 1 {
        buttons.push(tile_button(
            format!("call-strip-{key}"),
            t(if data.strip_visible {
                "chat:voice.stage.hideOthers"
            } else {
                "chat:voice.stage.showOthers"
            }),
            Icon::new(IconName::Users).weight(if data.strip_visible {
                Weight::Fill
            } else {
                Weight::Regular
            }),
            chat_click(&data.chat, |chat, _window, cx| chat.toggle_call_strip(cx)),
            cx,
        ));
    }
    let focus_channel = data.channel_id.clone();
    let focus_tile = tile.tile.clone();
    buttons.push(tile_button(
        format!("call-focus-{key}"),
        t(if focused {
            "chat:voice.stage.backToGrid"
        } else {
            "chat:voice.stage.enlarge"
        }),
        Icon::new(if focused {
            IconName::ArrowsInSimple
        } else {
            IconName::ArrowsOutSimple
        })
        .weight(Weight::Bold),
        chat_click(&data.chat, move |chat, _window, cx| {
            chat.toggle_call_focus(&focus_channel, focus_tile.clone(), cx)
        }),
        cx,
    ));
    let full_channel = data.channel_id.clone();
    let full_tile = tile.tile.clone();
    buttons.push(tile_button(
        format!("call-fullscreen-{key}"),
        t(if data.fullscreen {
            "chat:voice.stage.exitFullScreen"
        } else {
            "chat:voice.stage.fullScreen"
        }),
        Icon::new(if data.fullscreen {
            IconName::CornersIn
        } else {
            IconName::CornersOut
        })
        .weight(Weight::Bold),
        chat_click(&data.chat, move |chat, window, cx| {
            chat.toggle_call_fullscreen(&full_channel, full_tile.clone(), window, cx)
        }),
        cx,
    ));
    tile_controls_panel(
        format!("call-tile-controls-{key}"),
        group,
        active,
        buttons,
        window,
        cx,
    )
}
