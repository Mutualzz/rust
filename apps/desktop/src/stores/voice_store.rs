use std::collections::HashMap;

use gpui::{App, Global};
use mutualzz_client::soundboard::SoundboardSettings;
use mutualzz_client::voice::{ScreenStreamMixes, UserVoiceMixes};
use mutualzz_voice::session::UserAudioMix;
use mutualzz_voice::{DEFAULT_DEVICE_ID, DeviceOption};
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "voice_store.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PersistedVoiceStore {
    #[serde(flatten)]
    mixes: UserVoiceMixes,
    #[serde(flatten)]
    screen_mixes: ScreenStreamMixes,
    #[serde(flatten)]
    soundboard: SoundboardSettings,
    current_input_device_id: Option<String>,
    current_output_device_id: Option<String>,
    current_camera_device_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VoiceStore {
    pub mixes: UserVoiceMixes,
    pub screen_mixes: ScreenStreamMixes,
    pub soundboard: SoundboardSettings,
    pub recording_push_to_talk_key: bool,
    pub current_input_device_id: Option<String>,
    pub current_output_device_id: Option<String>,
    pub inputs: Vec<DeviceOption>,
    pub outputs: Vec<DeviceOption>,
    pub cameras: Vec<DeviceOption>,
    pub current_camera_device_id: Option<String>,
}

impl Global for VoiceStore {}

fn pick_device(options: &[DeviceOption], current: Option<String>) -> Option<String> {
    if let Some(current) = current
        && options.iter().any(|option| option.id == current)
    {
        return Some(current);
    }
    options
        .iter()
        .find(|option| option.id == DEFAULT_DEVICE_ID)
        .or_else(|| options.first())
        .map(|option| option.id.clone())
}

impl VoiceStore {
    pub fn user_audio_mix(&self, user_id: &str) -> UserAudioMix {
        UserAudioMix {
            muted: self.mixes.is_muted(user_id),
            volume: self.mixes.volume(user_id),
        }
    }

    pub fn screen_audio_mix(&self, user_id: &str) -> UserAudioMix {
        UserAudioMix {
            muted: self.screen_mixes.is_muted(user_id),
            volume: self.screen_mixes.volume(user_id),
        }
    }

    pub fn screen_audio_mixes(&self) -> HashMap<String, UserAudioMix> {
        self.screen_mixes
            .configured_users()
            .into_iter()
            .map(|user_id| {
                let mix = self.screen_audio_mix(&user_id);
                (user_id, mix)
            })
            .collect()
    }

    pub fn user_audio_mixes(&self) -> HashMap<String, UserAudioMix> {
        self.mixes
            .configured_users()
            .into_iter()
            .map(|user_id| {
                let mix = self.user_audio_mix(&user_id);
                (user_id, mix)
            })
            .collect()
    }

    pub fn apply_devices(&mut self, inputs: Vec<DeviceOption>, outputs: Vec<DeviceOption>) -> bool {
        let previous_input = self.current_input_device_id.clone();
        let previous_output = self.current_output_device_id.clone();
        self.current_input_device_id = pick_device(&inputs, self.current_input_device_id.take());
        self.current_output_device_id = pick_device(&outputs, self.current_output_device_id.take());
        self.inputs = inputs;
        self.outputs = outputs;
        let input_changed = previous_input != self.current_input_device_id;
        if input_changed || previous_output != self.current_output_device_id {
            self.save();
        }
        input_changed
    }

    pub fn apply_cameras(&mut self, cameras: Vec<DeviceOption>, camera_enabled: bool) {
        let current = self.current_camera_device_id.clone();
        let present = current
            .as_deref()
            .is_some_and(|device_id| cameras.iter().any(|camera| camera.id == device_id));
        if camera_enabled && !present {
            self.current_camera_device_id = pick_device(&cameras, None);
        } else if !camera_enabled && current.is_some() && !present {
            self.current_camera_device_id = None;
        }
        self.cameras = cameras;
        if current != self.current_camera_device_id {
            self.save();
        }
    }

    pub fn ensure_camera_selected(&mut self) {
        if self.current_camera_device_id.is_none() {
            self.current_camera_device_id = pick_device(&self.cameras, None);
            self.save();
        }
    }

    pub fn follows_system_default_input(&self) -> bool {
        self.current_input_device_id
            .as_deref()
            .is_none_or(|device_id| device_id == DEFAULT_DEVICE_ID)
    }

    pub fn save(&self) {
        persisted::save(
            STORE_FILE,
            &PersistedVoiceStore {
                mixes: self.mixes.clone(),
                screen_mixes: self.screen_mixes.clone(),
                soundboard: self.soundboard.clone(),
                current_input_device_id: self.current_input_device_id.clone(),
                current_output_device_id: self.current_output_device_id.clone(),
                current_camera_device_id: self.current_camera_device_id.clone(),
            },
        );
    }
}

pub fn init(cx: &mut App) {
    let persisted: PersistedVoiceStore = persisted::load(STORE_FILE);
    cx.set_global(VoiceStore {
        mixes: persisted.mixes,
        screen_mixes: persisted.screen_mixes,
        soundboard: persisted.soundboard,
        current_input_device_id: persisted.current_input_device_id,
        current_output_device_id: persisted.current_output_device_id,
        current_camera_device_id: persisted.current_camera_device_id,
        ..VoiceStore::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(id: &str) -> DeviceOption {
        DeviceOption {
            id: id.to_owned(),
            label: id.to_owned(),
        }
    }

    #[test]
    fn missing_devices_fall_back_to_default_then_first_like_electron() {
        let options = [option("default"), option("a"), option("b")];
        assert_eq!(
            pick_device(&options, Some("b".to_owned())).as_deref(),
            Some("b")
        );
        assert_eq!(
            pick_device(&options, Some("gone".to_owned())).as_deref(),
            Some("default")
        );
        assert_eq!(pick_device(&options[1..], None).as_deref(), Some("a"));
        assert_eq!(pick_device(&[], Some("a".to_owned())), None);
    }

    #[test]
    fn persisted_store_keeps_electron_keys() {
        let parsed: PersistedVoiceStore = serde_json::from_str(
            r#"{"userVoiceMutedByUser":["7"],"currentInputDeviceId":"default"}"#,
        )
        .expect("parses");
        assert!(parsed.mixes.is_muted("7"));
        assert_eq!(parsed.current_input_device_id.as_deref(), Some("default"));
        assert_eq!(parsed.current_output_device_id, None);
        assert_eq!(parsed.soundboard.soundboard_volume, 100);
    }

    #[test]
    fn soundboard_settings_round_trip_with_the_store() {
        let parsed: PersistedVoiceStore = serde_json::from_str(
            r#"{"soundboardVolume":40,"soundboardMutedByUser":["3"],"soundboardRecentPlays":["9"]}"#,
        )
        .expect("parses");
        assert_eq!(parsed.soundboard.soundboard_volume, 40);
        assert!(parsed.soundboard.is_user_muted("3"));
        let saved = serde_json::to_value(&parsed).expect("serializes");
        assert_eq!(saved["soundboardRecentPlays"], serde_json::json!(["9"]));
    }
}
