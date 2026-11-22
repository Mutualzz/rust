use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_ui::{StyledTypography, TextareaProps};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::markdown::markdown_input::element::MarkdownInputElements;

const COUNTER_OPACITY: f32 = 0.5;

pub struct MarkdownFieldProps {
    pub id: SharedString,
    pub value: String,
    pub placeholder: SharedString,
    pub max_length: Option<usize>,
}

pub fn profile_markdown_field(
    props: MarkdownFieldProps,
    rest: &RestClient,
    on_change: impl Fn(String, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let MarkdownFieldProps {
        id,
        value,
        placeholder,
        max_length,
    } = props;
    let length = value.encode_utf16().count();
    let atoms = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(
            ControlledInput::new(id, ControlledInputKind::Multi(TextareaProps::default()))
                .value(value)
                .placeholder(placeholder)
                .atoms(atoms)
                .emoji_autocomplete(rest.clone())
                .on_change(move |next, window, cx| {
                    if max_length.is_some_and(|max_length| next.encode_utf16().count() > max_length)
                    {
                        return;
                    }
                    on_change(next.to_string(), window, cx);
                }),
        )
        .children(max_length.map(|max_length| {
            div()
                .typography(TypographyLevel::BodyXs)
                .opacity(COUNTER_OPACITY)
                .text_right()
                .child(format!("{length}/{max_length}"))
        }))
        .into_any_element()
}
