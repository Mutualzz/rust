use mutualzz_protocol::User;
use serde::{Deserialize, Serialize};

pub const DEFAULT_OVERLAY_HOTKEY: &str = "Shift+\\";
pub const MIN_OVERLAY_OPACITY: f32 = 0.2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayToastFilter {
    #[default]
    All,
    Dms,
    Mentions,
    Off,
}

impl OverlayToastFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Dms, Self::Mentions, Self::Off];

    pub fn storage_key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Dms => "dms",
            Self::Mentions => "mentions",
            Self::Off => "off",
        }
    }

    pub fn from_storage_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|filter| filter.storage_key() == key)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::All => "settings:overlay.toastFilters.all",
            Self::Dms => "settings:overlay.toastFilters.dms",
            Self::Mentions => "settings:overlay.toastFilters.mentions",
            Self::Off => "settings:overlay.toastFilters.off",
        }
    }

    pub fn allows(self, is_direct: bool) -> bool {
        match self {
            Self::All => true,
            Self::Dms => is_direct,
            Self::Mentions => !is_direct,
            Self::Off => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayVoiceMembersFilter {
    #[default]
    Everyone,
    Speaking,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayVoiceNameDisplay {
    #[default]
    Always,
    Speaking,
    Never,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayVoiceAvatarSize {
    #[default]
    Small,
    Large,
}

pub trait OverlayChoice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    const LABEL_PREFIX: &'static str;

    fn storage_key(self) -> &'static str;

    fn from_storage_key(key: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|choice| choice.storage_key() == key)
    }

    fn label_key(self) -> String {
        format!("{}{}", Self::LABEL_PREFIX, self.storage_key())
    }
}

impl OverlayChoice for OverlayVoiceMembersFilter {
    const ALL: &'static [Self] = &[Self::Everyone, Self::Speaking];
    const LABEL_PREFIX: &'static str = "settings:overlay.voiceMembersOptions.";

    fn storage_key(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Speaking => "speaking",
        }
    }
}

impl OverlayChoice for OverlayVoiceNameDisplay {
    const ALL: &'static [Self] = &[Self::Always, Self::Speaking, Self::Never];
    const LABEL_PREFIX: &'static str = "settings:overlay.voiceNamesOptions.";

    fn storage_key(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Speaking => "speaking",
            Self::Never => "never",
        }
    }
}

impl OverlayChoice for OverlayVoiceAvatarSize {
    const ALL: &'static [Self] = &[Self::Small, Self::Large];
    const LABEL_PREFIX: &'static str = "settings:overlay.voiceAvatarSizes.";

    fn storage_key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Large => "large",
        }
    }
}

impl OverlayVoiceAvatarSize {
    pub fn avatar_size(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Large => 32.0,
        }
    }

    pub fn row_height(self) -> f32 {
        match self {
            Self::Small => 32.0,
            Self::Large => 40.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlaySettings {
    pub enabled: bool,
    pub hotkey: String,
    pub opacity: f32,
    pub toasts: OverlayToastFilter,
    pub voice_activity_toasts: bool,
    pub chat_channel_id: Option<String>,
    pub voice_members: OverlayVoiceMembersFilter,
    pub voice_names: OverlayVoiceNameDisplay,
    pub voice_avatar_size: OverlayVoiceAvatarSize,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            hotkey: DEFAULT_OVERLAY_HOTKEY.to_owned(),
            opacity: 1.0,
            toasts: OverlayToastFilter::All,
            voice_activity_toasts: true,
            chat_channel_id: None,
            voice_members: OverlayVoiceMembersFilter::Everyone,
            voice_names: OverlayVoiceNameDisplay::Always,
            voice_avatar_size: OverlayVoiceAvatarSize::Small,
        }
    }
}

impl OverlaySettings {
    pub fn clamped_opacity(&self) -> f32 {
        if self.opacity.is_finite() {
            self.opacity.clamp(MIN_OVERLAY_OPACITY, 1.0)
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPosition {
    pub x_ratio: f32,
    pub y_ratio: f32,
}

impl OverlayPosition {
    pub const fn new(x_ratio: f32, y_ratio: f32) -> Self {
        Self { x_ratio, y_ratio }
    }

    pub fn clamped(self) -> Self {
        let clamp = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self::new(clamp(self.x_ratio), clamp(self.y_ratio))
    }
}

#[derive(Debug, Clone)]
pub struct OverlayVoiceMember {
    pub user_id: String,
    pub user: Option<User>,
    pub member_avatar: Option<String>,
    pub name: String,
    pub name_color: Option<String>,
    pub speaking: bool,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub space_muted: bool,
    pub space_deafened: bool,
}

fn same_avatar_user(left: Option<&User>, right: Option<&User>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => {
            let default_color = |user: &User| {
                user.default_avatar
                    .as_ref()
                    .and_then(|avatar| avatar.color.clone())
            };
            left.id == right.id
                && left.avatar == right.avatar
                && default_color(left) == default_color(right)
        }
        (None, None) => true,
        _ => false,
    }
}

impl PartialEq for OverlayVoiceMember {
    fn eq(&self, other: &Self) -> bool {
        self.user_id == other.user_id
            && same_avatar_user(self.user.as_ref(), other.user.as_ref())
            && self.member_avatar == other.member_avatar
            && self.name == other.name
            && self.name_color == other.name_color
            && self.speaking == other.speaking
            && self.self_muted == other.self_muted
            && self.self_deafened == other.self_deafened
            && self.space_muted == other.space_muted
            && self.space_deafened == other.space_deafened
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OverlayVoiceControls {
    pub muted: bool,
    pub deafened: bool,
    pub space_muted: bool,
    pub space_deafened: bool,
    pub push_to_talk_active: bool,
}

impl OverlayVoiceControls {
    pub fn has_status(self) -> bool {
        self.muted || self.deafened || self.push_to_talk_active
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OverlayVoiceSnapshot {
    pub channel_name: Option<String>,
    pub members: Vec<OverlayVoiceMember>,
    pub controls: OverlayVoiceControls,
}

#[derive(Debug, Clone)]
pub struct OverlayToast {
    pub id: String,
    pub author: Option<User>,
    pub member_avatar: Option<String>,
    pub author_name: String,
    pub body: String,
    pub channel_id: String,
    pub message_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OverlayChatMessage {
    pub id: String,
    pub author_id: String,
    pub author: Option<User>,
    pub member_avatar: Option<String>,
    pub author_name: String,
    pub author_color: Option<String>,
    pub created_at_ms: i64,
    pub time: String,
    pub content: String,
    pub has_attachments: bool,
}

#[derive(Debug, Clone, Default)]
pub struct OverlayChatSnapshot {
    pub channel_id: Option<String>,
    pub channel_name: Option<String>,
    pub placeholder: String,
    pub can_send: bool,
    pub messages: Vec<OverlayChatMessage>,
    pub users: std::collections::HashMap<String, User>,
    pub member_names: std::collections::HashMap<String, String>,
    pub roles: Vec<mutualzz_protocol::Role>,
}

impl OverlayChatMessage {
    fn same_view(&self, other: &Self) -> bool {
        self.id == other.id
            && self.author_id == other.author_id
            && self.member_avatar == other.member_avatar
            && self.author_name == other.author_name
            && self.author_color == other.author_color
            && self.time == other.time
            && self.content == other.content
            && self.has_attachments == other.has_attachments
            && same_avatar_user(self.author.as_ref(), other.author.as_ref())
    }
}

impl OverlayChatSnapshot {
    pub fn same_view(&self, other: &Self) -> bool {
        self.channel_id == other.channel_id
            && self.channel_name == other.channel_name
            && self.placeholder == other.placeholder
            && self.can_send == other.can_send
            && self.member_names == other.member_names
            && self.messages.len() == other.messages.len()
            && self
                .messages
                .iter()
                .zip(&other.messages)
                .all(|(left, right)| left.same_view(right))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayAction {
    ToggleMute,
    ToggleDeafen,
    Disconnect,
    OpenMessage {
        channel_id: String,
        message_id: String,
    },
    SendMessage {
        channel_id: String,
        content: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn electron_overlay_settings_json_loads() {
        let settings: OverlaySettings =
            serde_json::from_str(r#"{"opacity":0.45,"toasts":"mentions"}"#).unwrap();
        assert!(!settings.enabled);
        assert_eq!(settings.hotkey, DEFAULT_OVERLAY_HOTKEY);
        assert_eq!(settings.toasts, OverlayToastFilter::Mentions);
        assert!((settings.opacity - 0.45).abs() < f32::EPSILON);
    }

    #[test]
    fn opacity_is_clamped_like_electron() {
        let settings = OverlaySettings {
            opacity: 0.05,
            ..OverlaySettings::default()
        };
        assert!((settings.clamped_opacity() - MIN_OVERLAY_OPACITY).abs() < f32::EPSILON);
    }

    #[test]
    fn toast_filter_matches_electron() {
        assert!(OverlayToastFilter::All.allows(true));
        assert!(OverlayToastFilter::All.allows(false));
        assert!(OverlayToastFilter::Dms.allows(true));
        assert!(!OverlayToastFilter::Dms.allows(false));
        assert!(!OverlayToastFilter::Mentions.allows(true));
        assert!(OverlayToastFilter::Mentions.allows(false));
        assert!(!OverlayToastFilter::Off.allows(true));
    }
}
