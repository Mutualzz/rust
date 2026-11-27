use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const DEFAULT_USER_VOICE_VOLUME: u32 = 100;
pub const MAX_USER_VOICE_VOLUME: u32 = 200;

pub fn clamp_user_volume(volume: f32) -> u32 {
    volume.round().clamp(0.0, MAX_USER_VOICE_VOLUME as f32) as u32
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UserVoiceMixes {
    pub user_voice_volume_by_user: HashMap<String, u32>,
    pub user_voice_muted_by_user: Vec<String>,
}

impl UserVoiceMixes {
    pub fn volume(&self, user_id: &str) -> u32 {
        self.user_voice_volume_by_user
            .get(user_id)
            .copied()
            .unwrap_or(DEFAULT_USER_VOICE_VOLUME)
    }

    pub fn is_muted(&self, user_id: &str) -> bool {
        self.user_voice_muted_by_user
            .iter()
            .any(|muted_user_id| muted_user_id == user_id)
    }

    pub fn set_volume(&mut self, user_id: &str, volume: f32) {
        let clamped = clamp_user_volume(volume);
        if clamped == DEFAULT_USER_VOICE_VOLUME {
            self.user_voice_volume_by_user.remove(user_id);
        } else {
            self.user_voice_volume_by_user
                .insert(user_id.to_owned(), clamped);
        }
    }

    pub fn set_muted(&mut self, user_id: &str, muted: bool) {
        self.user_voice_muted_by_user
            .retain(|muted_user_id| muted_user_id != user_id);
        if muted {
            self.user_voice_muted_by_user.push(user_id.to_owned());
        }
    }

    pub fn toggle_muted(&mut self, user_id: &str) {
        self.set_muted(user_id, !self.is_muted(user_id));
    }

    pub fn configured_users(&self) -> Vec<String> {
        let mut user_ids: Vec<String> = self
            .user_voice_volume_by_user
            .keys()
            .chain(self.user_voice_muted_by_user.iter())
            .cloned()
            .collect();
        user_ids.sort();
        user_ids.dedup();
        user_ids
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScreenStreamMixes {
    pub screen_stream_volume_by_user: HashMap<String, u32>,
    pub screen_stream_muted_by_user: Vec<String>,
}

impl ScreenStreamMixes {
    pub fn volume(&self, user_id: &str) -> u32 {
        self.screen_stream_volume_by_user
            .get(user_id)
            .copied()
            .unwrap_or(DEFAULT_USER_VOICE_VOLUME)
    }

    pub fn is_muted(&self, user_id: &str) -> bool {
        self.screen_stream_muted_by_user
            .iter()
            .any(|muted_user_id| muted_user_id == user_id)
    }

    pub fn set_volume(&mut self, user_id: &str, volume: f32) {
        let clamped = clamp_user_volume(volume);
        if clamped == DEFAULT_USER_VOICE_VOLUME {
            self.screen_stream_volume_by_user.remove(user_id);
        } else {
            self.screen_stream_volume_by_user
                .insert(user_id.to_owned(), clamped);
        }
    }

    pub fn set_muted(&mut self, user_id: &str, muted: bool) {
        self.screen_stream_muted_by_user
            .retain(|muted_user_id| muted_user_id != user_id);
        if muted {
            self.screen_stream_muted_by_user.push(user_id.to_owned());
        }
    }

    pub fn toggle_muted(&mut self, user_id: &str) {
        self.set_muted(user_id, !self.is_muted(user_id));
    }

    pub fn configured_users(&self) -> Vec<String> {
        let mut user_ids: Vec<String> = self
            .screen_stream_volume_by_user
            .keys()
            .chain(self.screen_stream_muted_by_user.iter())
            .cloned()
            .collect();
        user_ids.sort();
        user_ids.dedup();
        user_ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_volume_is_not_stored() {
        let mut mixes = UserVoiceMixes::default();
        mixes.set_volume("user", 150.4);
        assert_eq!(mixes.volume("user"), 150);
        mixes.set_volume("user", 100.0);
        assert!(mixes.user_voice_volume_by_user.is_empty());
        assert_eq!(mixes.volume("user"), DEFAULT_USER_VOICE_VOLUME);
    }

    #[test]
    fn volume_is_clamped_like_electron() {
        let mut mixes = UserVoiceMixes::default();
        mixes.set_volume("loud", 500.0);
        mixes.set_volume("quiet", -20.0);
        assert_eq!(mixes.volume("loud"), MAX_USER_VOICE_VOLUME);
        assert_eq!(mixes.volume("quiet"), 0);
    }

    #[test]
    fn screen_stream_mixes_use_electron_keys() {
        let mut mixes = ScreenStreamMixes::default();
        mixes.set_volume("user", 40.0);
        mixes.toggle_muted("user");
        assert_eq!(
            serde_json::to_value(&mixes).expect("serialize"),
            serde_json::json!({
                "screenStreamVolumeByUser": { "user": 40 },
                "screenStreamMutedByUser": ["user"]
            })
        );
        assert_eq!(mixes.configured_users(), ["user".to_owned()]);
    }

    #[test]
    fn muted_users_serialize_as_a_list() {
        let mut mixes = UserVoiceMixes::default();
        mixes.toggle_muted("user");
        assert!(mixes.is_muted("user"));
        assert_eq!(
            serde_json::to_value(&mixes).expect("serialize"),
            serde_json::json!({ "userVoiceVolumeByUser": {}, "userVoiceMutedByUser": ["user"] })
        );
        mixes.toggle_muted("user");
        assert!(!mixes.is_muted("user"));
    }
}
