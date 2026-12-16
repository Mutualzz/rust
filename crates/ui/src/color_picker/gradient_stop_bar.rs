use gpui::{
    AnyElement, App, BoxShadow, CursorStyle, DispatchPhase, ElementId, Entity, MouseButton,
    MouseMoveEvent, MouseUpEvent, SharedString, canvas, div, hsla, point, prelude::*, px, relative,
};
use mutualzz_ui_core::{is_light, negate, parse_linear_gradient, with_alpha};

use super::gradient::{clamp_stop_position, sort_stops_stable, to_linear_gradient};
use super::{PickerState, StopPointer, apply};
use crate::surface::{SurfaceLayers, surface};
use crate::use_theme::ActiveTheme;

const STOP_SIZE: f32 = 22.0;
const STOP_RADIUS: f32 = 6.0;
const STOP_BORDER: f32 = 2.0;
const SELECTED_SCALE: f32 = 1.1;
const BAR_HEIGHT: f32 = 28.0;
const BAR_RADIUS: f32 = 8.0;
const DRAG_THRESHOLD: f32 = 3.0;
const KEY_STEP: f64 = 1.0;
const SHIFT_KEY_STEP: f64 = 10.0;

fn shadow(color: gpui::Hsla, offset_y: f32, blur: f32, spread: f32, inset: bool) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.0), px(offset_y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    }
}

fn key_step(key: &str, shift: bool) -> Option<f64> {
    let step = if shift { SHIFT_KEY_STEP } else { KEY_STEP };
    match key {
        "left" | "down" => Some(-step),
        "right" | "up" => Some(step),
        _ => None,
    }
}

fn move_stop(state: &mut PickerState, stop_id: u64, desired: f64) {
    let position = clamp_stop_position(&state.stops, stop_id, desired);
    if let Some(stop) = state.stops.iter_mut().find(|stop| stop.id == stop_id) {
        stop.position = position;
    }
}

pub(super) fn gradient_stop_bar(
    id: &ElementId,
    state: &Entity<PickerState>,
    stop_label: SharedString,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let common = theme.colors.common;
    let snapshot = state.read(cx);
    let stops = snapshot.stops.clone();
    let selected_id = snapshot.selected().id;
    let dragging_id = snapshot
        .stop_pointer
        .filter(|pointer| pointer.dragging)
        .map(|pointer| pointer.stop_id);
    let bar_cell = snapshot.bar_bounds.clone();

    let handles: Vec<AnyElement> = stops
        .iter()
        .enumerate()
        .map(|(index, stop)| {
            let stop_id = stop.id;
            let selected = stop_id == selected_id;
            let color = stop.hsva.to_hsla();
            let outline = if is_light(color) {
                common.black
            } else {
                common.white
            };
            let stop_shadow = if selected {
                shadow(negate(outline), 0.0, 0.0, 1.0, false)
            } else {
                shadow(hsla(0.0, 0.0, 0.0, 0.3), 1.0, 2.0, 0.0, false)
            };
            let press_state = state.clone();
            let key_state = state.clone();
            div()
                .id(ElementId::from((
                    id.clone(),
                    SharedString::from(format!("stop-{stop_id}")),
                )))
                .role(gpui::accesskit::Role::Slider)
                .aria_label(SharedString::from(format!(
                    "{stop_label} {}, {}%",
                    index + 1,
                    stop.position.round()
                )))
                .absolute()
                .left(relative(stop.position as f32 / 100.0))
                .top(relative(0.5))
                .ml(px(-STOP_SIZE / 2.0))
                .mt(px(-STOP_SIZE / 2.0))
                .size(px(STOP_SIZE))
                .rounded(px(STOP_RADIUS))
                .border(px(STOP_BORDER))
                .border_color(if selected {
                    outline
                } else {
                    hsla(0.0, 0.0, 1.0, 0.7)
                })
                .bg(color)
                .shadow(vec![stop_shadow])
                .when(selected, |handle| handle.scale(SELECTED_SCALE))
                .cursor(if dragging_id == Some(stop_id) {
                    CursorStyle::ClosedHand
                } else {
                    CursorStyle::OpenHand
                })
                .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                    cx.stop_propagation();
                    press_state.update(cx, |state, cx| {
                        state.selected_id = stop_id;
                        state.stop_pointer = Some(StopPointer {
                            stop_id,
                            start_x: event.position.x,
                            dragging: false,
                        });
                        cx.notify();
                    });
                })
                .child(
                    crate::KeyTarget::new("stop-key")
                        .radius(px(STOP_RADIUS))
                        .on_key(move |event, window, cx| {
                            let keystroke = &event.keystroke;
                            let Some(step) =
                                key_step(keystroke.key.as_str(), keystroke.modifiers.shift)
                            else {
                                return;
                            };
                            cx.stop_propagation();
                            apply(&key_state, window, cx, |state| {
                                state.selected_id = stop_id;
                                let current = state
                                    .stops
                                    .iter()
                                    .find(|stop| stop.id == stop_id)
                                    .map_or(0.0, |stop| stop.position);
                                move_stop(state, stop_id, current + step);
                                sort_stops_stable(&mut state.stops);
                            });
                        }),
                )
                .into_any_element()
        })
        .collect();

    let track = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(STOP_SIZE / 2.0))
        .right(px(STOP_SIZE / 2.0))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _prepaint, _window, _cx| bar_cell.set(Some(bounds)),
            )
            .absolute()
            .inset_0(),
        )
        .children(handles);

    surface(
        div()
            .relative()
            .w_full()
            .h(px(BAR_HEIGHT))
            .rounded(px(BAR_RADIUS)),
        SurfaceLayers {
            gradient: parse_linear_gradient(&to_linear_gradient(90.0, &stops)),
            inset_shadows: vec![shadow(
                with_alpha(theme.colors.neutral, 30),
                0.0,
                0.0,
                1.0,
                true,
            )],
            ..SurfaceLayers::default()
        },
    )
    .child(track)
    .into_any_element()
}

pub(super) fn stop_drag_listeners(state: &Entity<PickerState>, cx: &App) -> AnyElement {
    let active = state.read(cx).stop_pointer.is_some();
    let move_state = state.clone();
    let release_state = state.clone();
    canvas(
        |_bounds, _window, _cx| {},
        move |_bounds, _prepaint, window, _cx| {
            if !active {
                return;
            }
            let move_state = move_state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let target = move_state.update(cx, |state, cx| {
                    let pointer = state.stop_pointer.as_mut()?;
                    if !pointer.dragging {
                        if f32::from((event.position.x - pointer.start_x).abs()) < DRAG_THRESHOLD {
                            return None;
                        }
                        pointer.dragging = true;
                        cx.notify();
                    }
                    let stop_id = pointer.stop_id;
                    let bounds = state.bar_bounds.get()?;
                    let width = f64::from(f32::from(bounds.size.width)).max(1.0);
                    let offset = f64::from(f32::from(event.position.x - bounds.left()));
                    Some((stop_id, (offset / width * 100.0).clamp(0.0, 100.0)))
                });
                if let Some((stop_id, desired)) = target {
                    apply(&move_state, window, cx, |state| {
                        move_stop(state, stop_id, desired)
                    });
                }
            });
            let release_state = release_state.clone();
            window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                release_state.update(cx, |state, cx| {
                    if state.stop_pointer.take().is_some() {
                        sort_stops_stable(&mut state.stops);
                        cx.notify();
                    }
                });
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_move_one_percent_and_shift_moves_ten() {
        assert_eq!(key_step("left", false), Some(-1.0));
        assert_eq!(key_step("up", true), Some(10.0));
        assert_eq!(key_step("enter", false), None);
    }
}
