use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString,
    Window, canvas, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::{CallPlayerCorner, PLAYER_HEIGHT, PLAYER_WIDTH, clamp_player};
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;

use crate::components::call::stage::call_tile::{CallTileLayout, TILE_RADIUS, call_tile};
use crate::components::call::stage::call_tile_controls::{tile_button, tile_controls_panel};
use crate::components::call::stage::{CallStageData, CallTileData, chat_click};
use crate::components::measured::measured;
use crate::stores::app_store::AppStore;

const AREA_EDGE: f32 = 16.0;
const AREA_TOP: f32 = 44.0;
const AREA_BOTTOM: f32 = 96.0;
const DRAG_THRESHOLD: f32 = 5.0;
const SNAP_DURATION: Duration = Duration::from_millis(160);
const SHADOW_LEVEL: usize = 3;

struct DragStart {
    pointer: Point<Pixels>,
    position: (f32, f32),
}

#[derive(Default)]
struct PlayerDrag {
    start: Option<DragStart>,
    dragged: Option<(f32, f32)>,
    snap: Option<(Instant, (f32, f32))>,
}

impl PlayerDrag {
    fn position(&self, corner: (f32, f32), area: (f32, f32)) -> ((f32, f32), bool) {
        if let Some((left, top)) = self.dragged {
            return (clamp_player(left, top, area), false);
        }
        let Some((since, from)) = self.snap else {
            return (corner, false);
        };
        let progress = since.elapsed().as_secs_f32() / SNAP_DURATION.as_secs_f32();
        if progress >= 1.0 || mutualzz_ui::reduced_motion() {
            return (corner, false);
        }
        let eased = gpui::css_ease(progress);
        let position = (
            from.0 + (corner.0 - from.0) * eased,
            from.1 + (corner.1 - from.1) * eased,
        );
        (position, true)
    }
}

pub fn floating_call_player(
    data: CallStageData,
    tile: CallTileData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let player = measured("call-player-area", window, cx, |size, window, cx| {
        let area = (f32::from(size.width), f32::from(size.height));
        player_element(&data, &tile, area, window, cx)
    });
    div()
        .absolute()
        .top(px(AREA_TOP))
        .right(px(AREA_EDGE))
        .bottom(px(AREA_BOTTOM))
        .left(px(AREA_EDGE))
        .flex()
        .child(player)
        .into_any_element()
}

fn player_element(
    data: &CallStageData,
    tile: &CallTileData,
    area: (f32, f32),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let drag = window.use_keyed_state("call-player-drag", cx, |_window, _cx| PlayerDrag::default());
    let corner = cx.global::<AppStore>().call_player_corner.position(area);
    let (position, snapping) = drag.read(cx).position(corner, area);
    if snapping {
        window.request_animation_frame();
    }
    let pressed = drag.read(cx).start.is_some();
    let dragging = drag.read(cx).dragged.is_some();
    let shadow = cx.theme().shadow(SHADOW_LEVEL);
    let group = SharedString::from("call-player");
    let video = call_tile(
        data,
        tile,
        CallTileLayout::new(PLAYER_WIDTH, PLAYER_HEIGHT).compact(),
        window,
        cx,
    );
    let return_channel = data.channel_id.clone();
    let press_channel = data.channel_id.clone();
    let press_chat = data.chat.clone();
    let buttons = vec![
        tile_button(
            "call-player-return".to_owned(),
            t("chat:voice.stage.returnToCall"),
            Icon::new(IconName::ArrowsOutSimple).weight(Weight::Bold),
            chat_click(&data.chat, move |chat, window, cx| {
                chat.open_channel_by_id(&return_channel, window, cx)
            }),
            cx,
        ),
        tile_button(
            "call-player-hide".to_owned(),
            t("chat:voice.stage.hidePlayer"),
            Icon::new(IconName::X).weight(Weight::Bold),
            chat_click(&data.chat, |chat, _window, cx| chat.hide_call_player(cx)),
            cx,
        ),
    ];
    let controls = tile_controls_panel(
        "call-player-controls".to_owned(),
        group.clone(),
        !dragging,
        buttons,
        window,
        cx,
    );
    let start_drag = drag.clone();
    div()
        .id("call-player")
        .group(group)
        .absolute()
        .left(px(position.0))
        .top(px(position.1))
        .w(px(PLAYER_WIDTH))
        .h(px(PLAYER_HEIGHT))
        .rounded(px(TILE_RADIUS))
        .shadow(shadow)
        .occlude()
        .user_select_none()
        .map(|player| {
            if dragging {
                player.cursor_grabbing()
            } else {
                player.cursor_pointer()
            }
        })
        .child(mutualzz_ui::occluder())
        .child(video)
        .child(controls)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_text_selection();
            let pointer = event.position;
            start_drag.update(cx, |drag, cx| {
                drag.start = Some(DragStart { pointer, position });
                drag.snap = None;
                cx.notify();
            });
        })
        .when(pressed, |player| {
            player.child(
                canvas(
                    |_bounds, _window, _cx| {},
                    move |_bounds, _state, window, _cx| {
                        let moving = drag.clone();
                        window.on_mouse_event(
                            move |event: &MouseMoveEvent, _phase, _window, cx| {
                                moving.update(cx, |drag, cx| {
                                    let Some(start) = &drag.start else {
                                        return;
                                    };
                                    let left = f32::from(event.position.x - start.pointer.x);
                                    let top = f32::from(event.position.y - start.pointer.y);
                                    if drag.dragged.is_none() && left.hypot(top) < DRAG_THRESHOLD {
                                        return;
                                    }
                                    drag.dragged = Some(clamp_player(
                                        start.position.0 + left,
                                        start.position.1 + top,
                                        area,
                                    ));
                                    cx.notify();
                                });
                            },
                        );
                        let releasing = drag.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, _phase, window, cx| {
                            if event.button != MouseButton::Left
                                || releasing.read(cx).start.is_none()
                            {
                                return;
                            }
                            let dropped = releasing.update(cx, |drag, cx| {
                                drag.start = None;
                                let dropped = drag.dragged.take();
                                drag.snap = dropped.map(|position| (Instant::now(), position));
                                cx.notify();
                                dropped
                            });
                            let Some((left, top)) = dropped else {
                                let _ = press_chat.update(cx, |chat, cx| {
                                    chat.open_channel_by_id(&press_channel, window, cx)
                                });
                                return;
                            };
                            cx.update_global::<AppStore, _>(|store, _cx| {
                                store.call_player_corner =
                                    CallPlayerCorner::nearest(left, top, area);
                                store.save();
                            });
                        });
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_0(),
            )
        })
        .into_any_element()
}
