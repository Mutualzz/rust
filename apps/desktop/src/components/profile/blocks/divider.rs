use gpui::{AnyElement, div, prelude::*, rgba};

use super::{BlockFrame, full_block};

const LINE_COLOR: u32 = 0xffffff47;
const DOTTED_COLOR: u32 = 0xffffff59;
const LINE_THICKNESS: f32 = 2.0;

pub fn divider_block(style: Option<&str>, frame: &BlockFrame) -> AnyElement {
    let style = style.unwrap_or("line");
    if style == "space" {
        return full_block().into_any_element();
    }
    let thickness = frame.scale.px(LINE_THICKNESS);
    full_block()
        .items_center()
        .justify_center()
        .child(if style == "dotted" {
            div()
                .w_full()
                .h(thickness)
                .border_t(thickness)
                .border_dashed()
                .border_color(rgba(DOTTED_COLOR))
        } else {
            div()
                .w_full()
                .h(thickness)
                .rounded_full()
                .bg(rgba(LINE_COLOR))
        })
        .into_any_element()
}
