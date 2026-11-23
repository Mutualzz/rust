use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{PaperProps, PaperVariant};

use crate::components::paper::paper;

const HIDDEN_ELEVATION: u8 = 5;
const HOVERED_ELEVATION: u8 = 1;
const HOVERED_ELEVATION_EMBOSSED: u8 = 3;

pub type RevealHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct EmbedSpoiler<'a> {
    pub key: &'a str,
    pub spoiler: bool,
    pub revealed: bool,
    pub border_radius: f32,
    pub on_reveal: RevealHandler,
}

pub fn message_embed_spoiler(
    spoiler: EmbedSpoiler,
    child: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let EmbedSpoiler {
        key,
        spoiler,
        revealed,
        border_radius,
        on_reveal,
    } = spoiler;
    if !spoiler {
        return child;
    }
    let id = SharedString::from(format!("spoiler-{key}"));
    let cover_id = SharedString::from(format!("spoiler-cover-{key}"));
    let hover_state = window.use_keyed_state(id.clone(), cx, |_window, _cx| false);
    let hovered = *hover_state.read(cx);
    let elevation = if revealed {
        0
    } else if hovered {
        crate::components::paper::embossed(HOVERED_ELEVATION_EMBOSSED, HOVERED_ELEVATION)
    } else {
        HIDDEN_ELEVATION
    };

    paper(
        PaperProps {
            variant: PaperVariant::Plain,
            elevation,
            ..PaperProps::default()
        },
        cx,
    )
    .id(id.clone())
    .transition_properties(
        &[
            gpui::TransitionProperty::Background,
            gpui::TransitionProperty::TextColor,
        ],
        std::time::Duration::from_millis(200),
        mutualzz_ui::css_ease_in_out,
    )
    .relative()
    .flex_none()
    .rounded(px(border_radius))
    .overflow_hidden()
    .child(
        div()
            .id("embed-spoiler-content")
            .transition_properties(
                &[gpui::TransitionProperty::Opacity],
                std::time::Duration::from_millis(200),
                mutualzz_ui::css_ease_in_out,
            )
            .when(!revealed, |content| content.opacity(0.0))
            .child(child),
    )
    .when(!revealed, |spoiler| {
        spoiler.user_select_none().child(
            div()
                .id(cover_id)
                .absolute()
                .inset_0()
                .cursor_pointer()
                .occlude()
                .on_hover(move |hovered, _window, cx| {
                    hover_state.update(cx, |state, cx| {
                        *state = *hovered;
                        cx.notify();
                    });
                })
                .on_click(move |_event, window, cx| on_reveal(window, cx)),
        )
    })
    .into_any_element()
}
