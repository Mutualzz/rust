use std::cmp::Reverse;
use std::collections::HashMap;

use anyhow::Result;
use mutualzz_protocol::{
    Channel, ChannelDeletePayload, ChannelType, MessageAckPayload, MessageMention,
    READ_STATE_TYPE_MESSAGES, ReadyPayload, Space, User, UserSettings,
};
use serde::Deserialize;

use crate::GatewayEvent;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessageReference {
    id: String,
    channel_id: String,
    author_id: Option<String>,
    author: Option<User>,
    content: Option<String>,
    #[serde(default)]
    mentions: Vec<MessageMention>,
}

const NOTIFICATION_PREVIEW_LENGTH: usize = 140;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageNotification {
    pub channel_id: String,
    pub message_id: String,
    pub author_name: String,
    pub preview: String,
}

fn notification_preview(content: Option<&str>) -> String {
    let content = content.map(str::trim).unwrap_or_default();
    if content.is_empty() {
        return "Sent a message".to_owned();
    }
    let mut preview: String = content.chars().take(NOTIFICATION_PREVIEW_LENGTH).collect();
    if content.chars().count() > NOTIFICATION_PREVIEW_LENGTH {
        preview.push('…');
    }
    preview
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadState {
    pub last_acked_id: Option<String>,
    pub mention_count: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnreadSummary {
    pub is_unread: bool,
    pub mention_count: u32,
}

#[derive(Default)]
pub struct ClientState {
    pub current_user: Option<User>,
    pub spaces: Vec<Space>,
    pub channels: HashMap<String, Channel>,
    pub read_states: HashMap<String, ReadState>,
    pub current_theme_id: Option<String>,
    pending_notifications: Vec<MessageNotification>,
}

impl ClientState {
    pub fn apply(&mut self, event: GatewayEvent) -> Result<()> {
        let GatewayEvent::Dispatch { name, data, .. } = event else {
            return Ok(());
        };
        match name.as_str() {
            "READY" => self.apply_ready(serde_json::from_value(data)?),
            "USER_SETTINGS_UPDATE" => self.apply_settings(serde_json::from_value(data)?),
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                self.upsert_channel(serde_json::from_value(data)?)
            }
            "CHANNEL_DELETE" => {
                let payload: ChannelDeletePayload = serde_json::from_value(data)?;
                self.channels.remove(&payload.id);
            }
            "MESSAGE_CREATE" => self.note_new_message(serde_json::from_value(data)?),
            "MESSAGE_ACK" => self.apply_ack(serde_json::from_value(data)?),
            _ => {}
        }
        Ok(())
    }

    fn apply_ready(&mut self, ready: ReadyPayload) {
        self.spaces.clear();
        self.channels.clear();
        for mut space in ready.spaces {
            for channel in space.channels.take().unwrap_or_default() {
                self.channels.insert(channel.id.clone(), channel);
            }
            self.spaces.push(space);
        }
        for channel in ready.channels {
            self.channels.insert(channel.id.clone(), channel);
        }
        self.read_states = ready
            .read_states
            .unwrap_or_default()
            .into_iter()
            .filter(|read_state| read_state.state_type == READ_STATE_TYPE_MESSAGES)
            .map(|read_state| {
                let state = ReadState {
                    last_acked_id: read_state.last_acked_id,
                    mention_count: read_state.mention_count,
                };
                (read_state.id, state)
            })
            .collect();
        self.current_user = Some(ready.user);
        self.current_theme_id = ready.settings.and_then(|settings| settings.current_theme);
    }

    fn apply_settings(&mut self, settings: UserSettings) {
        if let Some(theme_id) = settings.current_theme {
            self.current_theme_id = Some(theme_id);
        }
    }

    fn upsert_channel(&mut self, mut channel: Channel) {
        if let Some(existing) = self.channels.get_mut(&channel.id) {
            if channel.recipients.is_none() {
                channel.recipients = existing.recipients.take();
            }
            if channel.last_message_id.is_none() {
                channel.last_message_id = existing.last_message_id.take();
            }
        }
        self.channels.insert(channel.id.clone(), channel);
    }

    fn note_new_message(&mut self, message: MessageReference) {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.clone());
        let Some(channel) = self.channels.get_mut(&message.channel_id) else {
            return;
        };
        channel.last_message_id = Some(message.id.clone());
        let is_direct_message = channel.is_direct_message();

        let read_state = self
            .read_states
            .entry(message.channel_id.clone())
            .or_default();
        let is_own_message =
            current_user_id.is_some() && message.author_id.as_deref() == current_user_id.as_deref();
        if is_own_message {
            read_state.last_acked_id = Some(message.id);
            read_state.mention_count = 0;
            return;
        }

        let mentions_current_user =
            message
                .mentions
                .iter()
                .any(|mention| match mention.mention_type.as_str() {
                    "user" => {
                        current_user_id.is_some()
                            && mention.id.as_deref() == current_user_id.as_deref()
                    }
                    "everyone" | "here" => true,
                    _ => false,
                });
        if is_direct_message || mentions_current_user {
            read_state.mention_count += 1;
            let author_name = message
                .author
                .as_ref()
                .map(|author| author.display_name().to_owned())
                .unwrap_or_else(|| "Someone".to_owned());
            self.pending_notifications.push(MessageNotification {
                preview: notification_preview(message.content.as_deref()),
                channel_id: message.channel_id,
                message_id: message.id,
                author_name,
            });
        }
    }

    pub fn take_notifications(&mut self) -> Vec<MessageNotification> {
        std::mem::take(&mut self.pending_notifications)
    }

    fn apply_ack(&mut self, ack: MessageAckPayload) {
        if ack.state_type != READ_STATE_TYPE_MESSAGES {
            return;
        }
        let read_state = self.read_states.entry(ack.channel_id).or_default();
        if let Some(acked_id) = ack.last_acked_id {
            let is_newer = read_state
                .last_acked_id
                .as_deref()
                .is_none_or(|current| snowflake_value(&acked_id) >= snowflake_value(current));
            if is_newer {
                read_state.last_acked_id = Some(acked_id);
            }
        }
        read_state.mention_count = ack.mention_count;
    }

    pub fn mark_read(&mut self, channel_id: &str) -> Option<String> {
        let last_message_id = self.channels.get(channel_id)?.last_message_id.clone()?;
        let read_state = self.read_states.entry(channel_id.to_owned()).or_default();
        let already_read = read_state
            .last_acked_id
            .as_deref()
            .is_some_and(|acked| snowflake_value(acked) >= snowflake_value(&last_message_id));
        if already_read && read_state.mention_count == 0 {
            return None;
        }
        read_state.last_acked_id = Some(last_message_id.clone());
        read_state.mention_count = 0;
        Some(last_message_id)
    }

    pub fn channel_unread(&self, channel: &Channel) -> UnreadSummary {
        let read_state = self.read_states.get(&channel.id);
        let mention_count = read_state.map_or(0, |state| state.mention_count);
        let is_unread = match channel.last_message_id.as_deref() {
            None => false,
            Some(last_message_id) => read_state
                .and_then(|state| state.last_acked_id.as_deref())
                .is_none_or(|acked| snowflake_value(last_message_id) > snowflake_value(acked)),
        };
        UnreadSummary {
            is_unread: is_unread || mention_count > 0,
            mention_count,
        }
    }

    pub fn combined_unread<'channels>(
        &self,
        channels: impl IntoIterator<Item = &'channels Channel>,
    ) -> UnreadSummary {
        channels
            .into_iter()
            .map(|channel| self.channel_unread(channel))
            .fold(UnreadSummary::default(), |total, summary| UnreadSummary {
                is_unread: total.is_unread || summary.is_unread,
                mention_count: total.mention_count + summary.mention_count,
            })
    }

    pub fn channels_in_space(&self, space_id: &str) -> Vec<&Channel> {
        let mut channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| {
                channel.space_id.as_deref() == Some(space_id)
                    && channel.channel_type != ChannelType::Category
            })
            .collect();
        channels.sort_by_key(|channel| channel.position);
        channels
    }

    pub fn direct_message_channels(&self) -> Vec<&Channel> {
        let mut channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| channel.is_direct_message())
            .collect();
        channels.sort_by_key(|channel| {
            Reverse(snowflake_value(
                channel.last_message_id.as_deref().unwrap_or(&channel.id),
            ))
        });
        channels
    }

    pub fn channel_label(&self, channel: &Channel) -> String {
        if !channel.is_direct_message() {
            return format!("# {}", channel.name.as_deref().unwrap_or("unnamed"));
        }
        if let Some(name) = channel.name.as_deref().filter(|name| !name.is_empty()) {
            return name.to_owned();
        }
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        let other_names: Vec<&str> = channel
            .recipients
            .iter()
            .flatten()
            .filter(|recipient| Some(recipient.id.as_str()) != current_user_id)
            .map(User::display_name)
            .collect();
        if other_names.is_empty() {
            "Direct message".to_owned()
        } else {
            format!("@ {}", other_names.join(", "))
        }
    }
}

fn snowflake_value(id: &str) -> u64 {
    id.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dispatch(name: &str, data: serde_json::Value) -> GatewayEvent {
        GatewayEvent::Dispatch {
            name: name.to_owned(),
            sequence: None,
            data,
        }
    }

    fn state_with_dms() -> ClientState {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "me" },
                    "spaces": [],
                    "channels": [
                        {
                            "id": "100", "type": 3, "position": 0, "lastMessageId": "500",
                            "recipients": [
                                { "id": "1", "username": "me" },
                                { "id": "2", "username": "alice", "globalName": "Alice" }
                            ]
                        },
                        {
                            "id": "200", "type": 4, "position": 0, "lastMessageId": "900",
                            "recipients": [
                                { "id": "1", "username": "me" },
                                { "id": "3", "username": "bob" },
                                { "id": "4", "username": "carol" }
                            ]
                        }
                    ]
                }),
            ))
            .unwrap();
        state
    }

    #[test]
    fn direct_messages_sort_by_latest_message_and_label_the_other_people() {
        let state = state_with_dms();
        let labels: Vec<String> = state
            .direct_message_channels()
            .into_iter()
            .map(|channel| state.channel_label(channel))
            .collect();
        assert_eq!(labels, ["@ bob, carol", "@ Alice"]);
    }

    #[test]
    fn new_message_moves_a_direct_message_to_the_top() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1000", "channelId": "100" }),
            ))
            .unwrap();
        let first = state.direct_message_channels()[0];
        assert_eq!(first.id, "100");
    }

    #[test]
    fn unread_and_mentions_follow_messages_and_acks() {
        let mut state = state_with_dms();
        state.read_states.insert(
            "100".to_owned(),
            ReadState {
                last_acked_id: Some("500".to_owned()),
                mention_count: 0,
            },
        );
        let summary = |state: &ClientState| state.channel_unread(&state.channels["100"]);
        assert_eq!(summary(&state), UnreadSummary::default());

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "600", "channelId": "100", "authorId": "2" }),
            ))
            .unwrap();
        assert_eq!(
            summary(&state),
            UnreadSummary {
                is_unread: true,
                mention_count: 1
            }
        );

        assert_eq!(state.mark_read("100"), Some("600".to_owned()));
        assert_eq!(summary(&state), UnreadSummary::default());
        assert_eq!(state.mark_read("100"), None);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "700", "channelId": "100", "authorId": "1" }),
            ))
            .unwrap();
        assert_eq!(summary(&state), UnreadSummary::default());
    }

    #[test]
    fn mentions_in_space_channels_count_only_when_they_target_you() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "300", "type": 0, "position": 0, "spaceId": "50" }),
            ))
            .unwrap();
        let mention_count =
            |state: &ClientState| state.channel_unread(&state.channels["300"]).mention_count;

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1001", "channelId": "300", "authorId": "2", "mentions": [{ "type": "user", "id": "9" }] }),
            ))
            .unwrap();
        assert_eq!(mention_count(&state), 0);
        assert!(state.channel_unread(&state.channels["300"]).is_unread);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1002", "channelId": "300", "authorId": "2", "mentions": [{ "type": "user", "id": "1" }] }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1003", "channelId": "300", "authorId": "2", "mentions": [{ "type": "everyone" }] }),
            ))
            .unwrap();
        assert_eq!(mention_count(&state), 2);
    }

    #[test]
    fn mentions_and_direct_messages_queue_notifications() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({
                    "id": "800", "channelId": "100", "authorId": "2",
                    "author": { "id": "2", "username": "alice", "globalName": "Alice" },
                    "content": "  hey there  "
                }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "801", "channelId": "100", "authorId": "1", "content": "mine" }),
            ))
            .unwrap();

        let notifications = state.take_notifications();
        assert_eq!(
            notifications,
            [MessageNotification {
                channel_id: "100".to_owned(),
                message_id: "800".to_owned(),
                author_name: "Alice".to_owned(),
                preview: "hey there".to_owned(),
            }]
        );
        assert!(state.take_notifications().is_empty());
    }

    #[test]
    fn long_previews_are_cut_on_a_character_boundary() {
        let long_text = "é".repeat(NOTIFICATION_PREVIEW_LENGTH + 10);
        let preview = notification_preview(Some(&long_text));
        assert_eq!(preview.chars().count(), NOTIFICATION_PREVIEW_LENGTH + 1);
        assert!(preview.ends_with('…'));
        assert_eq!(notification_preview(None), "Sent a message");
    }

    #[test]
    fn ack_from_another_session_clears_the_channel() {
        let mut state = state_with_dms();
        assert!(state.channel_unread(&state.channels["200"]).is_unread);
        state
            .apply(dispatch(
                "MESSAGE_ACK",
                json!({ "channelId": "200", "lastAckedId": "900", "mentionCount": 0, "type": 0 }),
            ))
            .unwrap();
        assert_eq!(
            state.channel_unread(&state.channels["200"]),
            UnreadSummary::default()
        );
        let all = state.combined_unread(state.direct_message_channels());
        assert!(all.is_unread);
    }

    #[test]
    fn channel_update_without_recipients_keeps_them() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "CHANNEL_UPDATE",
                json!({ "id": "100", "type": 3, "position": 0 }),
            ))
            .unwrap();
        assert_eq!(state.channel_label(&state.channels["100"]), "@ Alice");

        state
            .apply(dispatch("CHANNEL_DELETE", json!({ "id": "100" })))
            .unwrap();
        assert!(!state.channels.contains_key("100"));
    }
}
