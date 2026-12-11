use gpui::{AnyElement, App, Entity, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{Button, ButtonProps, InputState, Textarea, TextareaProps};
use mutualzz_ui_core::theme_spacing;

use super::SupportAction;
use super::ticket_split_view::ticket_divider_color;

const GAP: f32 = 2.5;
const PADDING: f32 = 3.5;

pub struct TicketReplyBoxProps<'reply> {
    pub id: &'static str,
    pub input: &'reply Entity<InputState>,
    pub sending: bool,
    pub send_label: String,
    pub sending_label: String,
    pub on_send: SupportAction,
}

pub fn ticket_reply_box(props: TicketReplyBoxProps, cx: &App) -> AnyElement {
    let empty = props.input.read(cx).text().trim().is_empty();
    let on_send = props.on_send;
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_end()
        .w_full()
        .gap(theme_spacing(GAP))
        .p(theme_spacing(PADDING))
        .border_t_1()
        .border_color(ticket_divider_color(cx))
        .child(div().flex().flex_1().min_w_0().child(Textarea::new(
            props.id,
            props.input,
            TextareaProps {
                disabled: props.sending,
                ..TextareaProps::default()
            },
        )))
        .child(
            div().flex_none().child(
                Button::new(
                    "ticket-reply-send",
                    if props.sending {
                        props.sending_label
                    } else {
                        props.send_label
                    },
                    ButtonProps {
                        disabled: props.sending || empty,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::PaperPlaneRight).weight(Weight::Fill))
                .on_click(move |_event, window, cx| on_send(window, cx)),
            ),
        )
        .into_any_element()
}
