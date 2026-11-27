use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px, transparent_black};
use mutualzz_ui::{PaperProps, PaperVariant};
use mutualzz_ui_core::{TypographyColorValue, theme_spacing};

use crate::components::paper::paper;
use crate::stores::account_settings_store;

const SPOILER_RADIUS: f32 = 4.0;
const HIDDEN_ELEVATION: i8 = 5;
const HOVERED_ELEVATION: i8 = 1;
const HOVERED_ELEVATION_EMBOSSED: i8 = 3;

#[derive(Default, Clone, Copy)]
struct SpoilerState {
    revealed: bool,
    hovered: bool,
}

pub fn spoiler(
    id: SharedString,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let reveal_all = account_settings_store::messages(cx).reveal_all_spoilers;
    let state = window.use_keyed_state(id.clone(), cx, |_window, _cx| SpoilerState {
        revealed: reveal_all,
        hovered: false,
    });
    let SpoilerState { revealed, hovered } = *state.read(cx);
    let hover_state = state.clone();

    paper(
        PaperProps {
            variant: if revealed {
                PaperVariant::Elevation
            } else {
                PaperVariant::Plain
            },
            elevation: if revealed {
                0
            } else if hovered {
                crate::components::paper::embossed(HOVERED_ELEVATION_EMBOSSED, HOVERED_ELEVATION)
            } else {
                HIDDEN_ELEVATION
            },
            text_color: if revealed {
                PaperProps::default().text_color
            } else {
                TypographyColorValue::Custom(transparent_black())
            },
            ..PaperProps::default()
        },
        cx,
    )
    .id(id)
    .transition_properties(
        &[
            gpui::TransitionProperty::Background,
            gpui::TransitionProperty::TextColor,
        ],
        std::time::Duration::from_millis(200),
        mutualzz_ui::css_ease_in_out,
    )
    .flex_none()
    .rounded(px(SPOILER_RADIUS))
    .px(theme_spacing(0.25))
    .when(!revealed, |spoiler| {
        spoiler
            .cursor_pointer()
            .on_hover(move |hovered, _window, cx| {
                hover_state.update(cx, |state, cx| {
                    state.hovered = *hovered;
                    cx.notify();
                });
            })
            .on_click(move |_event, _window, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| {
                    state.revealed = true;
                    cx.notify();
                });
            })
    })
    .child(
        div()
            .id("spoiler-content")
            .transition_properties(
                &[gpui::TransitionProperty::Opacity],
                std::time::Duration::from_millis(200),
                mutualzz_ui::css_ease_in_out,
            )
            .when(!revealed, |content| content.opacity(0.0).user_select_none())
            .child(content),
    )
    .into_any_element()
}
