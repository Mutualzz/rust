use std::collections::HashMap;

use anyhow::Result;
use mutualzz_protocol::{Channel, ChannelType, ReadyPayload, Space, User};

use crate::GatewayEvent;

#[derive(Default)]
pub struct ClientState {
    pub current_user: Option<User>,
    pub spaces: Vec<Space>,
    pub channels: HashMap<String, Channel>,
}

impl ClientState {
    pub fn apply(&mut self, event: GatewayEvent) -> Result<()> {
        let GatewayEvent::Dispatch { name, data, .. } = event else {
            return Ok(());
        };
        if name == "READY" {
            self.apply_ready(serde_json::from_value(data)?);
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
}
