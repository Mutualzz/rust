use anyhow::Result;
use mutualzz_protocol::{Message, MessageDeletePayload};
use serde::Deserialize;
use serde_json::Value;

pub enum MessageEvent {
    Created(Message),
    Updated(Message),
    Deleted(MessageDeletePayload),
}

impl MessageEvent {
    pub fn parse(name: &str, data: &Value) -> Result<Option<Self>> {
        let event = match name {
            "MESSAGE_CREATE" => Self::Created(Message::deserialize(data)?),
            "MESSAGE_UPDATE" => Self::Updated(Message::deserialize(data)?),
            "MESSAGE_DELETE" => Self::Deleted(MessageDeletePayload::deserialize(data)?),
            _ => return Ok(None),
        };
        Ok(Some(event))
    }

    pub fn channel_id(&self) -> &str {
        match self {
            Self::Created(message) | Self::Updated(message) => &message.channel_id,
            Self::Deleted(payload) => &payload.channel_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageChange {
    Inserted(usize),
    Updated(usize),
    Removed(usize),
}

pub const HISTORY_PAGE_SIZE: usize = 50;

pub struct ChannelMessages {
    channel_id: String,
    messages: Vec<Message>,
    has_more_history: bool,
}

impl ChannelMessages {
    pub fn new(channel_id: String) -> Self {
        Self {
            channel_id,
            messages: Vec::new(),
            has_more_history: false,
        }
    }

    pub fn has_more_history(&self) -> bool {
        self.has_more_history
    }

    pub fn oldest_message_id(&self) -> Option<&str> {
        self.messages.first().map(|message| message.id.as_str())
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn load_history(&mut self, history: Vec<Message>) {
        self.has_more_history = history.len() >= HISTORY_PAGE_SIZE;
        let live_messages = std::mem::take(&mut self.messages);
        self.messages = history;
        for message in live_messages {
            if !self.contains(&message.id) {
                self.messages.push(message);
            }
        }
    }

    pub fn prepend_history(&mut self, older: Vec<Message>) -> usize {
        self.has_more_history = older.len() >= HISTORY_PAGE_SIZE;
        let new_messages: Vec<Message> = older
            .into_iter()
            .filter(|message| !self.contains(&message.id))
            .collect();
        let inserted_count = new_messages.len();
        self.messages.splice(0..0, new_messages);
        inserted_count
    }

    pub fn apply(&mut self, event: MessageEvent) -> Option<MessageChange> {
        if event.channel_id() != self.channel_id {
            return None;
        }
        match event {
            MessageEvent::Created(message) => {
                if self.contains(&message.id) {
                    return None;
                }
                self.messages.push(message);
                Some(MessageChange::Inserted(self.messages.len() - 1))
            }
            MessageEvent::Updated(mut message) => {
                let index = self.position(&message.id)?;
                let existing = &mut self.messages[index];
                if message.author.is_none() {
                    message.author = existing.author.take();
                }
                *existing = message;
                Some(MessageChange::Updated(index))
            }
            MessageEvent::Deleted(payload) => {
                let index = self.position(&payload.id)?;
                self.messages.remove(index);
                Some(MessageChange::Removed(index))
            }
        }
    }

    fn position(&self, message_id: &str) -> Option<usize> {
        self.messages
            .iter()
            .position(|message| message.id == message_id)
    }

    fn contains(&self, message_id: &str) -> bool {
        self.position(message_id).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(id: &str, channel_id: &str, content: &str) -> Message {
        Message::deserialize(&json!({
            "id": id,
            "channelId": channel_id,
            "content": content,
            "createdAt": "2026-11-15T12:00:00.000+00:00",
            "authorId": "1",
            "author": { "id": "1", "username": "tester" },
            "edited": false,
        }))
        .unwrap()
    }

    #[test]
    fn keeps_live_messages_that_arrive_before_history() {
        let mut channel = ChannelMessages::new("10".to_owned());
        assert_eq!(
            channel.apply(MessageEvent::Created(message("3", "10", "live"))),
            Some(MessageChange::Inserted(0))
        );

        channel.load_history(vec![message("1", "10", "old"), message("2", "10", "older")]);

        let ids: Vec<&str> = channel
            .messages()
            .iter()
            .map(|message| message.id.as_str())
            .collect();
        assert_eq!(ids, ["1", "2", "3"]);
    }

    #[test]
    fn ignores_events_for_other_channels_and_duplicates() {
        let mut channel = ChannelMessages::new("10".to_owned());
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "99", "elsewhere"))),
            None
        );
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "10", "here"))),
            Some(MessageChange::Inserted(0))
        );
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "10", "here"))),
            None
        );
        assert_eq!(channel.messages().len(), 1);
    }

    #[test]
    fn update_keeps_author_when_payload_has_none() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(vec![message("1", "10", "before")]);

        let mut edited = message("1", "10", "after");
        edited.author = None;
        assert_eq!(
            channel.apply(MessageEvent::Updated(edited)),
            Some(MessageChange::Updated(0))
        );

        let updated = &channel.messages()[0];
        assert_eq!(updated.content.as_deref(), Some("after"));
        assert_eq!(
            updated
                .author
                .as_ref()
                .map(|author| author.username.as_str()),
            Some("tester")
        );
    }

    #[test]
    fn delete_removes_the_message() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(vec![message("1", "10", "bye")]);
        let delete = MessageDeletePayload {
            id: "1".to_owned(),
            channel_id: "10".to_owned(),
        };
        assert_eq!(
            channel.apply(MessageEvent::Deleted(delete)),
            Some(MessageChange::Removed(0))
        );
        assert!(channel.messages().is_empty());
    }

    #[test]
    fn prepending_older_history_skips_duplicates_and_tracks_more() {
        let mut channel = ChannelMessages::new("10".to_owned());
        let full_page: Vec<Message> = (100..100 + HISTORY_PAGE_SIZE)
            .map(|id| message(&id.to_string(), "10", "page"))
            .collect();
        channel.load_history(full_page);
        assert!(channel.has_more_history());
        assert_eq!(channel.oldest_message_id(), Some("100"));

        let inserted = channel.prepend_history(vec![
            message("98", "10", "older"),
            message("99", "10", "old"),
            message("100", "10", "duplicate"),
        ]);
        assert_eq!(inserted, 2);
        assert!(!channel.has_more_history());
        assert_eq!(channel.oldest_message_id(), Some("98"));
        assert_eq!(channel.messages().len(), HISTORY_PAGE_SIZE + 2);
    }

    #[test]
    fn parses_gateway_event_names() {
        let data = json!({ "id": "1", "channelId": "10" });
        let parsed = MessageEvent::parse("MESSAGE_DELETE", &data).unwrap();
        assert!(matches!(parsed, Some(MessageEvent::Deleted(_))));
        assert!(
            MessageEvent::parse("TYPING_START", &data)
                .unwrap()
                .is_none()
        );
    }
}
