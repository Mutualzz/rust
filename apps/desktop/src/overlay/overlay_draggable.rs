use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, MouseButton, Pixels, Point, SharedString, Size, div, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ButtonColor, IconButton, IconButtonProps, PaperProps, PaperVariant};
use mutualzz_ui_core::{Color, Size as ComponentSize, SizeValue, Variant, theme_spacing};

use crate::components::paper::paper;
use crate::overlay::types::OverlayPosition;
use crate::stores::app_store::AppStore;

const PLACEHOLDER_ICON_SIZE: f32 = 24.0;
const PLACEHOLDER_RADIUS: f32 = 8.0;
const PLACEHOLDER_ELEVATION: i8 = 2;
const AREA_INSET: f32 = 4.0;
const PIN_BUTTON_OFFSET: f32 = -3.0;

struct DragStart {
    pointer: Point<Pixels>,
    position: OverlayPosition,
}

pub struct DraggableState {
    widget_id: &'static str,
    default_position: OverlayPosition,
    default_pinned: bool,
    position: OverlayPosition,
    pinned: bool,
    area_size: Option<Size<Pixels>>,
    widget_size: Option<Size<Pixels>>,
    drag: Option<DragStart>,
}

pub type SharedDraggableState = Rc<RefCell<DraggableState>>;

impl DraggableState {
    pub fn new(
        widget_id: &'static str,
        default_position: OverlayPosition,
        default_pinned: bool,
        cx: &App,
    ) -> Self {
        let store = cx.global::<AppStore>();
        Self {
            widget_id,
            default_position,
            default_pinned,
            position: store.overlay_position(widget_id, default_position),
            pinned: store.overlay_pinned(widget_id, default_pinned),
            area_size: None,
            widget_size: None,
            drag: None,
        }
    }

    pub fn shared(
        widget_id: &'static str,
        default_position: OverlayPosition,
        default_pinned: bool,
        cx: &App,
    ) -> SharedDraggableState {
        Rc::new(RefCell::new(Self::new(
            widget_id,
            default_position,
            default_pinned,
            cx,
        )))
    }

    pub fn reset(&mut self) {
        self.position = self.default_position;
        self.pinned = self.default_pinned;
        self.drag = None;
    }

    fn toggle_pinned(&mut self) -> (&'static str, bool) {
        self.pinned = !self.pinned;
        (self.widget_id, self.pinned)
    }

    fn free_space(&self) -> (f32, f32) {
        let (Some(area), Some(widget)) = (self.area_size, self.widget_size) else {
            return (0.0, 0.0);
        };
        (
            f32::from(area.width - widget.width),
            f32::from(area.height - widget.height),
        )
    }

    fn offset(&self) -> (f32, f32) {
        let (max_x, max_y) = self.free_space();
        (
            self.position.x_ratio * max_x.max(0.0),
            self.position.y_ratio * max_y.max(0.0),
        )
    }

    pub fn drag_to(&mut self, pointer: Point<Pixels>) -> bool {
        let Some(start) = self.drag.as_ref() else {
            return false;
        };
        let (max_x, max_y) = self.free_space();
        let next_ratio = |start_ratio: f32, max: f32, delta: f32| {
            if max > 0.0 {
                ((start_ratio * max + delta) / max).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.position = OverlayPosition::new(
            next_ratio(
                start.position.x_ratio,
                max_x,
                f32::from(pointer.x - start.pointer.x),
            ),
            next_ratio(
                start.position.y_ratio,
                max_y,
                f32::from(pointer.y - start.pointer.y),
            ),
        );
        true
    }

    pub fn finish_drag(&mut self) -> Option<(&'static str, OverlayPosition)> {
        self.drag.take()?;
        Some((self.widget_id, self.position))
    }
}

pub fn no_drag() -> Div {
    div().on_mouse_down(MouseButton::Left, |_event, _window, cx| {
        cx.stop_propagation();
    })
}

fn pin_button(state: &SharedDraggableState) -> AnyElement {
    let (widget_id, pinned) = {
        let state = state.borrow();
        (state.widget_id, state.pinned)
    };
    let toggle_state = state.clone();
    let label = if pinned {
        t("chat:overlay.unpin")
    } else {
        t("chat:overlay.pin")
    };
    let icon = Icon::new(IconName::PushPin).weight(if pinned {
        Weight::Fill
    } else {
        Weight::Regular
    });
    no_drag()
        .absolute()
        .top(theme_spacing(PIN_BUTTON_OFFSET))
        .right(theme_spacing(PIN_BUTTON_OFFSET))
        .child(
            IconButton::new(
                SharedString::from(format!("overlay-pin-{widget_id}")),
                icon,
                IconButtonProps {
                    variant: Variant::Solid,
                    color: ButtonColor::from(Color::Neutral),
                    size: SizeValue::Size(ComponentSize::Sm),
                    selected: pinned,
                    ..IconButtonProps::default()
                },
            )
            .aria_label(SharedString::from(label))
            .on_click(move |_event, window, cx| {
                let (widget_id, pinned) = toggle_state.borrow_mut().toggle_pinned();
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.set_overlay_pinned(widget_id, pinned);
                });
                window.refresh();
            }),
        )
        .into_any_element()
}

fn changed(previous: Option<Size<Pixels>>, next: Size<Pixels>) -> bool {
    previous != Some(next)
}

pub struct OverlayDraggableProps {
    pub interactive: bool,
    pub is_empty: bool,
    pub opacity: f32,
    pub placeholder_icon: IconName,
}

pub fn overlay_draggable(
    state: &SharedDraggableState,
    props: OverlayDraggableProps,
    content: AnyElement,
    cx: &App,
) -> Option<AnyElement> {
    let OverlayDraggableProps {
        interactive,
        is_empty,
        opacity,
        placeholder_icon,
    } = props;
    if !interactive && (is_empty || !state.borrow().pinned) {
        return None;
    }
    let (left, top) = state.borrow().offset();
    let widget_id = state.borrow().widget_id;
    let area_state = state.clone();
    let widget_state = state.clone();
    let press_state = state.clone();
    let body = if is_empty {
        paper(
            PaperProps {
                variant: PaperVariant::Outlined,
                elevation: PLACEHOLDER_ELEVATION,
                ..PaperProps::default()
            },
            cx,
        )
        .border_dashed()
        .rounded(px(PLACEHOLDER_RADIUS))
        .p(theme_spacing(2.0))
        .child(Icon::new(placeholder_icon).size(px(PLACEHOLDER_ICON_SIZE)))
        .into_any_element()
    } else {
        content
    };
    let widget = div()
        .id(widget_id)
        .absolute()
        .left(px(left))
        .top(px(top))
        .opacity(opacity)
        .when(interactive, |widget| widget.cursor_grab())
        .on_mouse_down(MouseButton::Left, move |event, window, _cx| {
            if !interactive {
                return;
            }
            window.prevent_text_selection();
            let mut state = press_state.borrow_mut();
            let position = state.position;
            state.drag = Some(DragStart {
                pointer: event.position,
                position,
            });
        })
        .child(body)
        .when(interactive, |widget| widget.child(pin_button(state)));
    let area = div()
        .absolute()
        .top(theme_spacing(AREA_INSET))
        .left(theme_spacing(AREA_INSET))
        .right(theme_spacing(AREA_INSET))
        .bottom(theme_spacing(AREA_INSET))
        .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, window, _cx| {
            let Some(bounds) = children.first() else {
                return;
            };
            let mut state = widget_state.borrow_mut();
            if changed(state.widget_size, bounds.size) {
                state.widget_size = Some(bounds.size);
                window.refresh();
            }
        })
        .child(widget);
    Some(
        div()
            .absolute()
            .inset_0()
            .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, window, _cx| {
                let Some(bounds) = children.first() else {
                    return;
                };
                let mut state = area_state.borrow_mut();
                if changed(state.area_size, bounds.size) {
                    state.area_size = Some(bounds.size);
                    window.refresh();
                }
            })
            .child(area)
            .into_any_element(),
    )
}
