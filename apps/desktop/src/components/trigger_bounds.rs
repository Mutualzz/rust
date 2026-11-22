use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Div, IntoElement, ParentElement, Pixels, div};

pub type TriggerBounds = Rc<Cell<Option<Bounds<Pixels>>>>;

pub fn trigger_bounds() -> TriggerBounds {
    Rc::new(Cell::new(None))
}

pub fn track_trigger_bounds(bounds: &TriggerBounds, trigger: impl IntoElement) -> Div {
    let cell = bounds.clone();
    div()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            cell.set(children_bounds.first().copied());
        })
        .child(trigger)
}
