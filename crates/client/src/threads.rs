use crate::ClientState;
use crate::markdown::{MarkdownRole, markdown_plain_text};
use mutualzz_protocol::{ChannelType, Message};

pub const THREAD_AUTO_ARCHIVE_MINUTES: [u32; 4] = [60, 1440, 4320, 10080];
pub const DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES: u32 = 1440;
pub const THREAD_NAME_MAX_LENGTH: usize = 100;
const STARTER_NAME_LENGTH: usize = 40;

pub fn auto_archive_label_key(minutes: u32) -> String {
    format!("chat:threads.autoArchive{minutes}")
}

pub fn thread_name_from_message(content: Option<&str>) -> String {
    let text = markdown_plain_text(content.unwrap_or_default(), MarkdownRole::Chat);
    let text = text.trim();
    let utf16_length: usize = text.chars().map(char::len_utf16).sum();
    if utf16_length <= STARTER_NAME_LENGTH {
        return text.to_owned();
    }
    let mut taken = 0;
    let mut shortened = String::new();
    for character in text.chars() {
        taken += character.len_utf16();
        if taken > STARTER_NAME_LENGTH {
            break;
        }
        shortened.push(character);
    }
    format!("{}…", shortened.trim_end())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageThreadAction {
    Open(String),
    Create { parent_id: String },
}

pub fn message_thread_action(
    state: &ClientState,
    message: &Message,
) -> Option<MessageThreadAction> {
    let channel_id = message.channel_id.as_str();
    let channel = state.channels.get(channel_id)?;
    if channel.channel_type != ChannelType::Text || channel.space_id.is_none() {
        return None;
    }
    let existing_id = state
        .thread_for_starter_message(&message.id)
        .map(|thread| thread.id.clone())
        .or_else(|| message.thread.as_ref().map(|summary| summary.id.clone()));
    if let Some(thread_id) = existing_id {
        return Some(MessageThreadAction::Open(thread_id));
    }
    state
        .can_create_thread(channel_id, false)
        .then(|| MessageThreadAction::Create {
            parent_id: channel_id.to_owned(),
        })
}

pub fn thread_label_key(is_forum_post: bool, label: &str) -> String {
    if is_forum_post {
        format!("chat:forum.topic.{label}")
    } else {
        format!("chat:threads.{label}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_messages_keep_their_text() {
        assert_eq!(
            thread_name_from_message(Some("hello **there**")),
            "hello there"
        );
        assert_eq!(thread_name_from_message(None), "");
    }

    #[test]
    fn long_messages_are_cut_at_forty_characters() {
        let content = "This message is definitely longer than forty characters";
        assert_eq!(
            thread_name_from_message(Some(content)),
            "This message is definitely longer than f…"
        );
    }

    #[test]
    fn auto_archive_options_have_labels() {
        assert_eq!(auto_archive_label_key(60), "chat:threads.autoArchive60");
        assert!(THREAD_AUTO_ARCHIVE_MINUTES.contains(&DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES));
    }
}
