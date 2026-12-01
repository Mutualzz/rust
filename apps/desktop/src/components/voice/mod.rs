pub mod member_drag;
pub mod member_row;
pub mod screen_share_picker;
pub mod video_view;

use gpui::{AnyElement, Hsla, div, prelude::*, px, svg};
use gpui_phosphor::{Icon, IconName, Weight};

use crate::assets::VOICE_SLASH_ICON;

pub fn headphones_off_icon(size: f32, color: Hsla) -> AnyElement {
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .child(
            Icon::new(IconName::Headphones)
                .weight(Weight::Fill)
                .size(px(size))
                .color(color),
        )
        .child(
            svg()
                .path(VOICE_SLASH_ICON)
                .absolute()
                .top_0()
                .left_0()
                .size(px(size))
                .text_color(color),
        )
        .into_any_element()
}
