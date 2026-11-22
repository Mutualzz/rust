use gpui::{Div, div, prelude::*, px};
use gpui_phosphor::Icon;

pub fn icon_slot(size: f32, icon: Icon) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .self_center()
        .size(px(size))
        .child(icon.size(px(size)))
}
