use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, CursorStyle, ElementId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, SharedString, TransitionProperty, Window, canvas, div, prelude::*, px,
};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::dynamic_elevation;

use crate::components::paper;

const HIT_AREA_WIDTH: f32 = 6.0;
const LINE_WIDTH: f32 = 2.0;
const LINE_ELEVATION_EMBOSSED: i8 = 4;
const LINE_TRANSITION: Duration = Duration::from_millis(120);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    Left,
    Right,
}

type ResizeCallback = Rc<dyn Fn(f32, &mut App)>;
type AppCallback = Rc<dyn Fn(&mut App)>;

pub struct PanelResizeBarProps {
    pub id: SharedString,
    pub edge: ResizeEdge,
    pub width: f32,
    pub disabled: bool,
    pub measure_parent: bool,
    pub on_resize: ResizeCallback,
    pub on_reset: Option<AppCallback>,
    pub on_finish: AppCallback,
}

pub fn panel_resize_bar(
    props: PanelResizeBarProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let PanelResizeBarProps {
        id,
        edge,
        width,
        disabled,
        measure_parent,
        on_resize,
        on_reset,
        on_finish,
    } = props;
    let drag = window.use_keyed_state(
        ElementId::from(SharedString::from(format!("{id}-drag"))),
        cx,
        |_window, _cx| None::<(Pixels, f32)>,
    );
    let parent_width = window
        .use_keyed_state(
            ElementId::from(SharedString::from(format!("{id}-parent-width"))),
            cx,
            |_window, _cx| Rc::new(Cell::new(None::<f32>)),
        )
        .read(cx)
        .clone();
    let dragging = drag.read(cx).is_some();
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let resting = paper::prefer_embossed()
        .then(|| dynamic_elevation(theme.colors.surface.solid(), LINE_ELEVATION_EMBOSSED));
    let group = SharedString::from(format!("{id}-group"));
    let line_background = if dragging && !disabled {
        Some(primary)
    } else {
        resting
    };
    let line = div()
        .id(ElementId::from(SharedString::from(format!("{id}-line"))))
        .w(px(LINE_WIDTH))
        .h_full()
        .transition_properties(
            &[TransitionProperty::Background],
            LINE_TRANSITION,
            gpui::css_ease,
        )
        .when_some(line_background, |line, background| line.bg(background))
        .when(!disabled, |line| {
            line.group_hover(group.clone(), move |style| style.bg(primary))
        });
    let start_drag = drag.clone();
    let start_parent_width = parent_width.clone();
    let handle = div()
        .id(ElementId::from(id.clone()))
        .group(group)
        .role(gpui::accesskit::Role::Splitter)
        .aria_orientation(gpui::accesskit::Orientation::Vertical)
        .aria_numeric_value(f64::from(width.round()))
        .absolute()
        .top_0()
        .bottom_0()
        .map(|handle| match edge {
            ResizeEdge::Left => handle.left_0().justify_start(),
            ResizeEdge::Right => handle.right_0().justify_end(),
        })
        .w(px(HIT_AREA_WIDTH))
        .flex()
        .flex_row()
        .cursor(if disabled {
            CursorStyle::OperationNotAllowed
        } else {
            CursorStyle::ResizeColumn
        })
        .user_select_none()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                if disabled {
                    return;
                }
                cx.stop_propagation();
                window.prevent_default();
                if event.click_count == 2
                    && let Some(on_reset) = on_reset.as_ref()
                {
                    start_drag.update(cx, |drag, _cx| *drag = None);
                    on_reset(cx);
                    window.refresh();
                    return;
                }
                let start_width = if measure_parent {
                    start_parent_width.get().unwrap_or(width)
                } else {
                    width
                };
                start_drag.update(cx, |drag, _cx| {
                    *drag = Some((event.position.x, start_width))
                });
                window.refresh();
            },
        )
        .child(line)
        .when(dragging, |handle| {
            let tracking = drag.clone();
            let on_resize = on_resize.clone();
            let on_finish = on_finish.clone();
            handle.child(
                canvas(
                    |_bounds, _window, _cx| {},
                    move |_bounds, _state, window, _cx| {
                        window.set_window_cursor_style(CursorStyle::ResizeColumn);
                        let moving = tracking.clone();
                        let resize = on_resize.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, _phase, window, cx| {
                            let Some((start_x, start_width)) = *moving.read(cx) else {
                                return;
                            };
                            let direction = match edge {
                                ResizeEdge::Right => 1.0,
                                ResizeEdge::Left => -1.0,
                            };
                            resize(
                                start_width + f32::from(event.position.x - start_x) * direction,
                                cx,
                            );
                            window.refresh();
                        });
                        let releasing = tracking.clone();
                        let finish = on_finish.clone();
                        window.on_mouse_event(move |_event: &MouseUpEvent, _phase, window, cx| {
                            if releasing.read(cx).is_none() {
                                return;
                            }
                            releasing.update(cx, |drag, _cx| *drag = None);
                            finish(cx);
                            window.refresh();
                        });
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_0(),
            )
        });
    if !measure_parent {
        return handle.into_any_element();
    }
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            canvas(
                move |bounds, _window, _cx| parent_width.set(Some(f32::from(bounds.size.width))),
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(handle)
        .into_any_element()
}
