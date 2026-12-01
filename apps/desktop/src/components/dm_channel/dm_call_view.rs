use gpui::{
    AnyElement, App, CursorStyle, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, SharedString,
    Window, canvas, div, prelude::*, px,
};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::dynamic_elevation;

use crate::components::call::stage::CallStageData;
use crate::components::call::stage::stage_view::call_stage;
use crate::components::paper::embossed;
use crate::stores::app_store::{AppStore, MIN_DM_CALL_VIEW_HEIGHT};

const RESERVED_CHAT_HEIGHT: f32 = 280.0;
const RESIZE_BAR_HEIGHT: f32 = 4.0;

#[derive(Default)]
struct ResizeDrag(Option<(Pixels, f32)>);

pub fn visible_height(saved_height: f32, viewport_height: f32) -> f32 {
    saved_height.min((viewport_height - RESERVED_CHAT_HEIGHT).max(MIN_DM_CALL_VIEW_HEIGHT))
}

fn resize_bar(has_video: bool, height: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let drag = window.use_keyed_state("dm-call-resize", cx, |_window, _cx| ResizeDrag::default());
    let surface = cx.theme().colors.surface.solid();
    let resting = embossed(Some(dynamic_elevation(surface, 4)), None);
    let hover = dynamic_elevation(surface, embossed(6, 2));
    let dragging = drag.read(cx).0.is_some();
    let start_drag = drag.clone();
    let tracking = drag.clone();
    div()
        .id("dm-call-resize-bar")
        .flex_none()
        .w_full()
        .h(px(RESIZE_BAR_HEIGHT))
        .cursor(CursorStyle::ResizeRow)
        .when_some(resting, |bar, background| bar.bg(background))
        .hover(move |style| style.bg(hover))
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_text_selection();
            start_drag.update(cx, |drag, cx| {
                drag.0 = Some((event.position.y, height));
                cx.notify();
            });
        })
        .when(dragging, |bar| {
            bar.child(
                canvas(
                    |_bounds, _window, _cx| {},
                    move |_bounds, _state, window, _cx| {
                        let moving = tracking.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, _phase, window, cx| {
                            let Some((start_y, start_height)) = moving.read(cx).0 else {
                                return;
                            };
                            let next_height = start_height + f32::from(event.position.y - start_y);
                            cx.update_global::<AppStore, _>(|store, _cx| {
                                store.set_dm_call_height(has_video, next_height)
                            });
                            window.refresh();
                        });
                        let releasing = tracking.clone();
                        window.on_mouse_event(move |_event: &MouseUpEvent, _phase, window, cx| {
                            if releasing.read(cx).0.is_none() {
                                return;
                            }
                            releasing.update(cx, |drag, _cx| drag.0 = None);
                            cx.global::<AppStore>().save();
                            window.refresh();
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

pub fn dm_call_view(data: CallStageData, window: &mut Window, cx: &mut App) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    let height = visible_height(
        cx.global::<AppStore>().dm_call_height(data.has_video),
        f32::from(window.viewport_size().height),
    );
    let stage = call_stage(&data, window, cx);
    let resize_bar = resize_bar(data.has_video, height, window, cx);
    div()
        .id(SharedString::from(format!("dm-call-{}", data.channel_id)))
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .h(px(height))
        .bg(dynamic_elevation(surface, embossed(1, 0)))
        .overflow_hidden()
        .child(stage)
        .child(resize_bar)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chat_keeps_its_reserved_height() {
        assert_eq!(visible_height(480.0, 1000.0), 480.0);
        assert_eq!(visible_height(800.0, 1000.0), 720.0);
        assert_eq!(visible_height(480.0, 400.0), MIN_DM_CALL_VIEW_HEIGHT);
    }
}
