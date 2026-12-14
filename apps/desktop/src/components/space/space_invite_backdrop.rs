use gpui::{AnyElement, ObjectFit, div, img, prelude::*};

const OVERLAY_ALPHA: f32 = 0.45;

pub fn space_invite_backdrop(background_url: Option<String>, child: AnyElement) -> AnyElement {
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .when_some(background_url, |backdrop, url| {
            backdrop
                .child(
                    img(url)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(gpui::black().opacity(OVERLAY_ALPHA)),
                )
        })
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .w_full()
                .items_center()
                .justify_center()
                .child(child),
        )
        .into_any_element()
}
