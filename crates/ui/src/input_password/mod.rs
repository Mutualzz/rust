mod helpers;

pub use helpers::{password_icon_size, resolve_password_icon_color};

use gpui::{App, Entity, Hsla, div, prelude::*, px, svg};

use crate::assets::{HIDE_PASSWORD_ICON, SHOW_PASSWORD_ICON};
use crate::input_base::InputState;

const TOGGLE_RADIUS: f32 = 4.0;

pub fn password_toggle(
    state: &Entity<InputState>,
    icon_size: f32,
    icon_color: Hsla,
    disabled: bool,
    cx: &App,
) -> impl IntoElement {
    let visible = state.read(cx).password_visible();
    let state = state.clone();

    div()
        .id("password-toggle")
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(TOGGLE_RADIUS))
        .when(!disabled, |toggle| {
            toggle
                .cursor_pointer()
                .on_click(move |_event, _window, cx| {
                    state.update(cx, |state, cx| state.toggle_password_visible(cx));
                })
        })
        .child(
            svg()
                .path(if visible {
                    HIDE_PASSWORD_ICON
                } else {
                    SHOW_PASSWORD_ICON
                })
                .size(px(icon_size))
                .text_color(icon_color),
        )
}
