use std::collections::HashMap;

use anyhow::Result;
use mutualzz_protocol::{Channel, ChannelType, ReadyPayload, Space, User, UserSettings};

use crate::GatewayEvent;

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
