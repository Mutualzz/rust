use std::collections::HashMap;

use gpui::{App, Context, Entity, Global, SharedString, Subscription, Window, prelude::*};
use mutualzz_client::support::TICKET_MESSAGE_MAX_LENGTH;
use mutualzz_ui::{InputState, InputStateEvent};

const REPLY_MIN_ROWS: usize = 1;
const REPLY_MAX_ROWS: usize = 8;

#[derive(Default)]
struct TicketDrafts(HashMap<String, SharedString>);

impl Global for TicketDrafts {}

impl TicketDrafts {
    fn set(&mut self, key: &str, text: &str) {
        if text.is_empty() {
            self.0.remove(key);
        } else {
            self.0
                .insert(key.to_owned(), SharedString::from(text.to_owned()));
        }
    }
}

pub fn clear_ticket_draft(key: &str, cx: &mut App) {
    cx.default_global::<TicketDrafts>().set(key, "");
}

pub fn ticket_reply_input<Owner: 'static>(
    key: String,
    placeholder: String,
    window: &mut Window,
    cx: &mut Context<Owner>,
) -> (Entity<InputState>, Subscription) {
    let draft = cx.default_global::<TicketDrafts>().0.get(&key).cloned();
    let input = cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(REPLY_MIN_ROWS, Some(REPLY_MAX_ROWS))
            .with_max_length(TICKET_MESSAGE_MAX_LENGTH)
            .with_placeholder(placeholder)
    });
    if let Some(draft) = draft {
        input.update(cx, |input, cx| input.set_content(draft, window, cx));
    }
    let subscription = cx.subscribe(
        &input,
        move |_owner, input, _event: &InputStateEvent, cx| {
            let text = input.read(cx).text().to_owned();
            cx.default_global::<TicketDrafts>().set(&key, &text);
            cx.notify();
        },
    );
    (input, subscription)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_drafts_are_dropped() {
        let mut drafts = TicketDrafts::default();
        drafts.set("user:1", "hello");
        assert_eq!(
            drafts.0.get("user:1").map(SharedString::as_ref),
            Some("hello")
        );
        drafts.set("user:1", "");
        assert!(drafts.0.is_empty());
    }
}
