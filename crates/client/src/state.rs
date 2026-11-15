use std::cmp::Reverse;
use std::collections::HashMap;

use anyhow::Result;
use mutualzz_protocol::{
    Channel, ChannelDeletePayload, ChannelType, ReadyPayload, Space, User, UserSettings,
};
use serde::Deserialize;

use crate::GatewayEvent;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessageReference {
    id: String,
    channel_id: String,
}

#[derive(Default)]
pub struct ClientState {
    pub current_user: Option<User>,
    pub spaces: Vec<Space>,
    pub channels: HashMap<String, Channel>,
    pub current_theme_id: Option<String>,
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
        if let Some(channel) = self.channels.get_mut(&message.channel_id) {
            channel.last_message_id = Some(message.id);
        }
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
