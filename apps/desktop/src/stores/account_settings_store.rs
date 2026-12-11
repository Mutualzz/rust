use gpui::{App, Global};
use mutualzz_client::voice::{DEFAULT_PUSH_TO_TALK_KEY, VoiceInputMode, sensitivity_to_threshold};
use mutualzz_client::{MessagePreferences, PrivacyPreferences};
use mutualzz_voice::noise::NoiseQuality;
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "account_settings_store.json";
pub const DEFAULT_VOICE_INPUT_SENSITIVITY: f32 = 35.0;
pub const DEFAULT_VOICE_VOLUME: u32 = 100;
pub const MAX_VOICE_VOLUME: u32 = 200;
const MAX_VOICE_INPUT_SENSITIVITY: f32 = 100.0;

pub fn clamp_voice_volume(value: f32) -> u32 {
    value.round().clamp(0.0, MAX_VOICE_VOLUME as f32) as u32
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LocalAccountSettings {
    pub voice_input_mode: VoiceInputMode,
    pub voice_input_sensitivity: f32,
    pub voice_input_sensitivity_auto: bool,
    pub noise_suppression: bool,
    pub noise_suppression_quality: NoiseQuality,
    pub microphone_volume: u32,
    pub speaker_volume: u32,
    pub push_to_talk_key: String,
}

impl Default for LocalAccountSettings {
    fn default() -> Self {
        Self {
            voice_input_mode: VoiceInputMode::default(),
            voice_input_sensitivity: DEFAULT_VOICE_INPUT_SENSITIVITY,
            voice_input_sensitivity_auto: true,
            noise_suppression: true,
            noise_suppression_quality: NoiseQuality::Standard,
            microphone_volume: DEFAULT_VOICE_VOLUME,
            speaker_volume: DEFAULT_VOICE_VOLUME,
            push_to_talk_key: DEFAULT_PUSH_TO_TALK_KEY.to_owned(),
        }
    }
}

impl LocalAccountSettings {
    pub fn speaking_threshold(&self) -> f32 {
        sensitivity_to_threshold(
            self.voice_input_sensitivity,
            self.voice_input_sensitivity_auto,
        )
    }

    pub fn set_voice_input_sensitivity(&mut self, value: f32) {
        self.voice_input_sensitivity = value.clamp(0.0, MAX_VOICE_INPUT_SENSITIVITY);
    }
}

#[derive(Default)]
pub struct AccountSettingsStore {
    pub messages: MessagePreferences,
    pub privacy: PrivacyPreferences,
    pub local: LocalAccountSettings,
}

impl Global for AccountSettingsStore {}

pub fn init(cx: &mut App) {
    cx.set_global(AccountSettingsStore {
        local: persisted::load(STORE_FILE),
        ..AccountSettingsStore::default()
    });
}

pub fn local(cx: &App) -> &LocalAccountSettings {
    &cx.global::<AccountSettingsStore>().local
}

pub fn update_local(cx: &mut App, update: impl FnOnce(&mut LocalAccountSettings)) {
    let store = cx.global_mut::<AccountSettingsStore>();
    update(&mut store.local);
    persisted::save(STORE_FILE, &store.local);
}

pub fn messages(cx: &App) -> &MessagePreferences {
    &cx.global::<AccountSettingsStore>().messages
}

pub fn privacy(cx: &App) -> &PrivacyPreferences {
    &cx.global::<AccountSettingsStore>().privacy
}

pub fn set_privacy(privacy: PrivacyPreferences, cx: &mut App) {
    if cx.global::<AccountSettingsStore>().privacy != privacy {
        cx.global_mut::<AccountSettingsStore>().privacy = privacy;
    }
}

pub fn set_messages(messages: MessagePreferences, cx: &mut App) {
    if cx.global::<AccountSettingsStore>().messages != messages {
        cx.global_mut::<AccountSettingsStore>().messages = messages;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_settings_match_electron_defaults_and_clamps() {
        let mut settings = LocalAccountSettings::default();
        assert_eq!(settings.voice_input_sensitivity, 35.0);
        assert!(settings.voice_input_sensitivity_auto);
        assert_eq!(settings.microphone_volume, 100);
        assert_eq!(settings.speaker_volume, 100);
        settings.set_voice_input_sensitivity(140.0);
        assert_eq!(settings.voice_input_sensitivity, 100.0);
        assert_eq!(clamp_voice_volume(250.4), 200);
        assert_eq!(clamp_voice_volume(-3.0), 0);
        assert_eq!(clamp_voice_volume(149.6), 150);
        let parsed: LocalAccountSettings =
            serde_json::from_str(r#"{"pushToTalkKey":"KeyV","speakerVolume":80}"#).expect("parses");
        assert_eq!(parsed.push_to_talk_key, "KeyV");
        assert_eq!(parsed.speaker_volume, 80);
        assert_eq!(parsed.microphone_volume, 100);
    }
}
