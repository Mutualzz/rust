use gpui::{
    App, Context, Div, ElementId, Entity, FontWeight, IntoElement, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use mutualzz_ui::{
    InputState, InputStateEvent, StyledTypography, Surface, Textarea, TextareaProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::modals::modal_form::{modal_card, modal_title};

const MODAL_WIDTH_FRACTION: f32 = 0.25;
const REASON_ROWS: usize = 3;

pub fn staff_modal_card(padding: f32, window: &Window, cx: &App) -> Surface {
    let width = f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION;
    modal_card(false, window, cx)
        .p(theme_spacing(padding))
        .w(px(width))
}

pub fn staff_modal_title(text: impl Into<SharedString>) -> Div {
    modal_title(text, None)
}

pub fn staff_modal_body(text: impl Into<SharedString>) -> Div {
    div().typography(TypographyLevel::BodyMd).child(text.into())
}

pub fn staff_modal_field(
    label: impl Into<SharedString>,
    spacing: f32,
    field: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(spacing))
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::BOLD)
                .child(label.into()),
        )
        .child(field)
}

pub fn reason_textarea(id: impl Into<ElementId>, input: &Entity<InputState>) -> Textarea {
    Textarea::new(id, input, TextareaProps::default())
}

pub fn reason_input<Modal: 'static>(
    placeholder: impl Into<SharedString>,
    cx: &mut Context<Modal>,
) -> (Entity<InputState>, Subscription) {
    let input = cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(REASON_ROWS, None)
            .with_placeholder(placeholder)
    });
    let subscription = notify_on_edit(&input, cx);
    (input, subscription)
}

pub fn limited_reason_input<Modal: 'static>(
    placeholder: impl Into<SharedString>,
    max_length: usize,
    cx: &mut Context<Modal>,
) -> (Entity<InputState>, Subscription) {
    let input = cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(REASON_ROWS, None)
            .with_max_length(max_length)
            .with_placeholder(placeholder)
    });
    let subscription = notify_on_edit(&input, cx);
    (input, subscription)
}

pub fn notify_on_edit<Modal: 'static>(
    input: &Entity<InputState>,
    cx: &mut Context<Modal>,
) -> Subscription {
    cx.subscribe(input, |_modal, _input, _event: &InputStateEvent, cx| {
        cx.notify()
    })
}

pub fn trimmed_text(input: &Entity<InputState>, cx: &App) -> String {
    input.read(cx).text().trim().to_owned()
}

pub fn optional_reason(input: &Entity<InputState>, cx: &App) -> Option<String> {
    Some(trimmed_text(input, cx)).filter(|reason| !reason.is_empty())
}
