use gpui::{AnyElement, App, ObjectFit, div, hsla, img, prelude::*, px};

use super::cube_avatar;

const BACKDROP_ALPHA: f32 = 0.2;

pub fn remote_avatar(src: Option<&str>, size: f32, cx: &App) -> AnyElement {
    let fallback = cube_avatar(size, cx);
    let Some(src) = src.filter(|src| !src.is_empty()) else {
        return fallback();
    };
    div()
        .flex()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .bg(hsla(0.0, 0.0, 0.0, BACKDROP_ALPHA))
        .child(
            img(src.to_owned())
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(fallback),
        )
        .into_any_element()
}
