use std::cell::Cell;
use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, ElementId, Pixels, Window, div, prelude::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopoverPlacement {
    Left,
    Right,
}

pub type OpenPopout = Rc<dyn Fn(Bounds<Pixels>, PopoverPlacement, &mut Window, &mut App)>;

pub fn profile_trigger(
    id: impl Into<ElementId>,
    placement: PopoverPlacement,
    child: impl IntoElement,
    on_open: OpenPopout,
) -> AnyElement {
    let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let record = bounds.clone();
    div()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            record.set(children_bounds.first().copied());
        })
        .id(id)
        .cursor_pointer()
        .on_click(move |_event, window, cx| {
            if let Some(anchor) = bounds.get() {
                cx.stop_propagation();
                on_open(anchor, placement, window, cx);
            }
        })
        .child(child)
        .into_any_element()
}
