use std::time::Instant;

use gpui::{AnyElement, App, Div, Hsla, SharedString, Window, div, prelude::*};
use mutualzz_protocol::DisplayNameStyle;

use crate::components::profile::display_name::profile_display_name;
use crate::stores::font_store;

pub struct UserDisplayNameProps<'a> {
    pub id: SharedString,
    pub text: &'a str,
    pub user_id: Option<&'a str>,
    pub style: Option<&'a DisplayNameStyle>,
    pub fallback_color: Option<Hsla>,
}

pub fn user_display_name(
    props: UserDisplayNameProps,
    styled: impl Fn() -> Div + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(style) = props.style else {
        return styled().child(props.text.to_owned()).into_any_element();
    };
    let font = style
        .font
        .as_deref()
        .and_then(|font| font_store::resolved_family(Some(font), props.user_id, cx));
    let hover =
        window.use_keyed_state(props.id.clone(), cx, |_window, _cx| Option::<Instant>::None);
    let animating_since = *hover.read(cx);
    let name = profile_display_name(
        props.text,
        Some(style),
        animating_since,
        props.fallback_color,
        move || styled().when_some(font.clone(), |name, font| name.font_family(font)),
        window,
        cx,
    );
    div()
        .id(props.id)
        .flex()
        .min_w_0()
        .on_hover(move |hovered, _window, cx| {
            let hovered = *hovered;
            hover.update(cx, |since, cx| {
                *since = hovered.then(Instant::now);
                cx.notify();
            });
        })
        .child(name)
        .into_any_element()
}
