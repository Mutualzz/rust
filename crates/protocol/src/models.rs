use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyPayload {
    pub session_id: String,
    pub user: User,
    pub spaces: Vec<Space>,
    pub channels: Vec<Channel>,
    pub settings: Option<UserSettings>,
    pub read_states: Option<Vec<ReadStatePayload>>,
    #[serde(default)]
    pub space_notification_settings: Option<Vec<SpaceNotificationSettings>>,
    #[serde(default)]
    pub space_channel_follows: Option<Vec<SpaceChannelFollows>>,
    #[serde(default)]
    pub merged_presences: HashMap<String, PresencePayload>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub users: Vec<User>,
    #[serde(default)]
    pub presence_schedule: Option<serde_json::Value>,
    #[serde(default)]
    pub custom_status_schedule: Option<serde_json::Value>,
    #[serde(default)]
    pub expressions: Vec<Expression>,
    #[serde(default)]
    pub bookmarked_message_ids: Option<Vec<String>>,
    #[serde(default)]
    pub reminders: Option<Vec<MessageReminder>>,
    #[serde(default)]
    pub scheduled_messages: Option<Vec<ScheduledMessage>>,
    #[serde(default)]
    pub unread_notification_count: Option<u32>,
    #[serde(default)]
    pub themes: Vec<ApiTheme>,
    #[serde(default)]
    pub saved_themes: Vec<ApiTheme>,
    #[serde(default)]
    pub voice_states: Option<Vec<crate::VoiceState>>,
    #[serde(default)]
    pub calls: Option<Vec<crate::ApiCall>>,
    #[serde(default)]
    pub threads: Option<Vec<Channel>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiThemeCommonColors {
    pub white: String,
    pub black: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiThemeColors {
    pub common: Option<ApiThemeCommonColors>,
    pub primary: String,
    pub neutral: String,
    pub background: String,
    pub surface: String,
    pub danger: String,
    pub warning: String,
    pub info: String,
    pub success: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiThemeTypographyColors {
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub muted: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiThemeTypography {
    #[serde(default)]
    pub font_family: Option<String>,
    pub colors: ApiThemeTypographyColors,
    #[serde(default)]
    pub levels: Option<std::collections::BTreeMap<String, ApiTypographyLevel>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTypographyLevel {
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default)]
    pub line_height: Option<serde_json::Value>,
    #[serde(default)]
    pub font_weight: Option<serde_json::Value>,
    #[serde(default)]
    pub letter_spacing: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTheme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub adaptive: bool,
    #[serde(rename = "type")]
    pub kind: String,
    pub style: String,
    pub colors: ApiThemeColors,
    pub typography: ApiThemeTypography,
    #[serde(default)]
    pub author_id: Option<String>,
    #[serde(default)]
    pub space_id: Option<String>,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default)]
    pub wallpaper: Option<serde_json::Value>,
    #[serde(default, skip_serializing)]
    pub visibility: Option<String>,
    #[serde(default, skip_serializing)]
    pub status: Option<String>,
    #[serde(default, skip_serializing)]
    pub use_count: Option<u64>,
    #[serde(default, skip_serializing)]
    pub remixed_from_id: Option<String>,
    #[serde(default, skip_serializing)]
    pub author: Option<ApiThemeAuthor>,
}

impl ApiTheme {
    pub fn is_public(&self) -> bool {
        self.visibility.as_deref() == Some("public")
    }

    pub fn is_removed(&self) -> bool {
        self.status.as_deref() == Some("removed")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiThemeAuthor {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
}

impl ApiThemeAuthor {
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageBookmark {
    pub message_id: String,
    pub channel_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkWithMessage {
    pub message_id: String,
    pub channel_id: String,
    pub message: Message,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderWithMessage {
    pub message_id: String,
    pub message: Message,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReminder {
    pub message_id: String,
    pub channel_id: String,
    pub remind_at: String,
    #[serde(default)]
    pub fired_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScheduledMessageStatus {
    Pending,
    Sending,
    Failed,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledMessage {
    pub id: String,
    pub channel_id: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub replied_to_id: Option<String>,
    #[serde(default)]
    pub mention_reply: bool,
    #[serde(default)]
    pub expression_ids: Vec<String>,
    #[serde(default)]
    pub shared_post_id: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    pub scheduled_for: String,
    pub status: ScheduledMessageStatus,
    #[serde(default)]
    pub failure_reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxNotification {
    pub id: String,
    #[serde(rename = "type")]
    pub notification_type: String,
    #[serde(default)]
    pub actor_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub message_id: Option<String>,
    #[serde(default)]
    pub data: HashMap<String, String>,
    pub created_at: String,
    #[serde(default)]
    pub read_at: Option<String>,
}

pub const RELATIONSHIP_FRIEND: u8 = 0;
pub const RELATIONSHIP_BLOCKED: u8 = 1;
pub const RELATIONSHIP_INCOMING_REQUEST: u8 = 2;
pub const RELATIONSHIP_OUTGOING_REQUEST: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Relationship {
    pub id: String,
    pub user_id: String,
    pub other_user_id: String,
    #[serde(rename = "type")]
    pub relationship_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipDeletePayload {
    pub user_id: String,
    pub other_user_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresencePayload {
    pub status: String,
    #[serde(default)]
    pub activities: Vec<serde_json::Value>,
    pub afk: Option<bool>,
    pub since: Option<i64>,
    pub device: Option<String>,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypingStartPayload {
    pub channel_id: String,
    pub user_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceUpdatePayload {
    pub user_id: String,
    pub presence: PresencePayload,
}

fn deserialize_number_or_string<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumberOrString {
        Number(u8),
        Text(String),
    }
    match NumberOrString::deserialize(deserializer)? {
        NumberOrString::Number(value) => Ok(value),
        NumberOrString::Text(text) => text.trim().parse().map_err(serde::de::Error::custom),
    }
}

fn deserialize_present<'de, D, Value>(deserializer: D) -> Result<Option<Option<Value>>, D::Error>
where
    D: serde::Deserializer<'de>,
    Value: Deserialize<'de>,
{
    Option::<Value>::deserialize(deserializer).map(Some)
}

pub const MESSAGE_TYPE_DEFAULT: u8 = 0;
pub const MESSAGE_TYPE_REPLY: u8 = 1;
pub const MESSAGE_TYPE_SYSTEM: u8 = 2;
pub const MESSAGE_TYPE_CALL_MISSED: u8 = 3;
pub const MESSAGE_TYPE_CALL_ENDED: u8 = 4;
pub const MESSAGE_TYPE_CHANNEL_PINNED: u8 = 5;
pub const MESSAGE_TYPE_MEMBER_JOIN: u8 = 6;
pub const MESSAGE_TYPE_AUTOMOD_ALERT: u8 = 7;
pub const MESSAGE_FLAG_EPHEMERAL: u64 = 1;
pub const SYSTEM_USER_ID: &str = "1";
pub const READ_STATE_TYPE_MESSAGES: u8 = 0;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadStatePayload {
    pub id: String,
    pub last_acked_id: Option<String>,
    #[serde(default)]
    pub mention_count: u32,
    #[serde(rename = "type", default)]
    pub state_type: u8,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub flags: u64,
    #[serde(default)]
    pub notification_level: Option<u8>,
    #[serde(default)]
    pub muted_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelFollow {
    pub channel_id: String,
    pub followed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceChannelFollows {
    pub space_id: String,
    #[serde(default)]
    pub hide_unfollowed: bool,
    #[serde(default)]
    pub follows: Vec<ChannelFollow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceNotificationSettings {
    pub space_id: String,
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub muted_until: Option<String>,
    #[serde(default)]
    pub suppress_everyone: bool,
    #[serde(default)]
    pub suppress_roles: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageAckPayload {
    pub channel_id: String,
    pub last_acked_id: Option<String>,
    #[serde(default)]
    pub mention_count: u32,
    #[serde(rename = "type", default)]
    pub state_type: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MessageMention {
    #[serde(rename = "type")]
    pub mention_type: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    #[serde(default, deserialize_with = "deserialize_present")]
    pub current_theme: Option<Option<String>>,
    pub space_positions: Option<Vec<String>>,
    #[serde(default)]
    pub prefer_embossed: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_present")]
    pub current_icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_present")]
    pub onboarding_step: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_present")]
    pub last_seen_changelog_id: Option<Option<String>>,
    #[serde(default)]
    pub reduced_motion: Option<bool>,
    #[serde(default)]
    pub cosmetic_animation: Option<String>,
    #[serde(default)]
    pub high_contrast: Option<bool>,
    #[serde(default)]
    pub default_member_list_visible: Option<bool>,
    #[serde(default)]
    pub ui_density: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_self_mute: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_self_deaf: Option<bool>,
    #[serde(default)]
    pub nsfw_enabled: Option<bool>,
    #[serde(default)]
    pub show_tour: Option<bool>,
    #[serde(default)]
    pub profile_editor_tour_seen: Option<bool>,
    #[serde(flatten)]
    pub message_preferences: MessagePreferencesPatch,
    #[serde(flatten)]
    pub notification_preferences: NotificationPreferencesPatch,
    #[serde(flatten)]
    pub privacy_preferences: PrivacyPreferencesPatch,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyPreferencesPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who_can_dm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_visibility: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub convert_emoticons: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_space_insights: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferencesPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push_direct_messages: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push_mentions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_activity: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_recent_activity: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePreferencesPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_font_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_role_colors_in_messages: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_role_icons: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_typing_indicators: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_custom_typing_emojis: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_typing_indicators: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_link_embeds: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif_autoplay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_all_spoilers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_reaction_emojis: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_emojis: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_gifs: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_stickers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_sounds: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_emoji_picker: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_gif_picker: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_sticker_picker: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_markdown_toolbar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_with_mention: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub default_avatar: Option<DefaultAvatar>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub previous_avatars: Option<Vec<String>>,
    #[serde(default)]
    pub discord_id: Option<String>,
    #[serde(default)]
    pub display_name_style: Option<DisplayNameStyle>,
    #[serde(default)]
    pub typing_emojis: Option<TypingEmojis>,
    #[serde(default)]
    pub typing_emoji_animation: Option<String>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub badge_settings: Option<BadgeSettings>,
    #[serde(default)]
    pub equipped_cosmetics: Option<crate::EquippedCosmetics>,
    #[serde(default)]
    pub created_at: Option<String>,
}

pub const USER_FLAG_VERIFIED: u32 = 1;

pub const USER_BADGE_FLAGS: [(&str, u32); 10] = [
    ("Founder", 5),
    ("Staff", 0),
    ("Employee", 30),
    ("Developer", 31),
    ("CommunityHelper", 42),
    ("Artist", 43),
    ("Creator", 44),
    ("BugHunter", 41),
    ("Tester", 6),
    ("EarlySupporter", 40),
];

pub const USER_FLAG_SYSTEM: u32 = 2;

pub const ALWAYS_VISIBLE_BADGES: [&str; 2] = ["Staff", "Employee"];

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgeSettings {
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
}

pub fn is_badge(name: &str) -> bool {
    USER_BADGE_FLAGS.iter().any(|(badge, _bit)| *badge == name)
}

pub fn is_always_visible_badge(name: &str) -> bool {
    ALWAYS_VISIBLE_BADGES.contains(&name)
}

pub fn normalize_badge_settings(settings: &BadgeSettings) -> Option<BadgeSettings> {
    let mut order: Vec<String> = Vec::new();
    for badge in &settings.order {
        if is_badge(badge) && !order.contains(badge) {
            order.push(badge.clone());
        }
    }
    let mut hidden: Vec<String> = Vec::new();
    for badge in &settings.hidden {
        if is_badge(badge) && !is_always_visible_badge(badge) && !hidden.contains(badge) {
            hidden.push(badge.clone());
        }
    }
    (!order.is_empty() || !hidden.is_empty()).then_some(BadgeSettings { order, hidden })
}

impl User {
    pub fn flag_bits(&self) -> u64 {
        self.flags.as_ref().map_or(0, BitfieldValue::bits)
    }

    pub fn has_flag(&self, bit: u32) -> bool {
        self.flag_bits() & (1_u64 << bit) != 0
    }

    pub fn badges(&self) -> Vec<&'static str> {
        USER_BADGE_FLAGS
            .iter()
            .filter(|(_, bit)| self.has_flag(*bit))
            .map(|(name, _)| *name)
            .collect()
    }

    pub fn ordered_badges(&self, order: &[String]) -> Vec<&'static str> {
        let earned = self.badges();
        let preferred = order
            .iter()
            .filter_map(|name| earned.iter().copied().find(|badge| *badge == name.as_str()));
        let mut ordered: Vec<&'static str> = Vec::with_capacity(earned.len());
        for badge in preferred.chain(earned.iter().copied()) {
            if !ordered.contains(&badge) {
                ordered.push(badge);
            }
        }
        ordered
    }

    pub fn visible_badges(&self, settings: Option<&BadgeSettings>) -> Vec<&'static str> {
        let Some(settings) = settings else {
            return self.badges();
        };
        self.ordered_badges(&settings.order)
            .into_iter()
            .filter(|badge| {
                is_always_visible_badge(badge)
                    || !settings
                        .hidden
                        .iter()
                        .any(|hidden| hidden.as_str() == *badge)
            })
            .collect()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileConnection {
    pub provider: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub external_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileConnections {
    #[serde(default)]
    pub connections: Vec<ProfileConnection>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayNameStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TypingEmoji {
    Unicode {
        value: String,
    },
    #[serde(rename_all = "camelCase")]
    Expression {
        id: String,
        name: String,
        animated: bool,
        asset_hash: String,
        #[serde(default)]
        space_id: Option<String>,
    },
}

pub type TypingEmojis = [TypingEmoji; 3];

pub const TYPING_EMOJI_ANIMATIONS: [&str; 6] =
    ["bounce", "shimmer", "wave", "pulse", "spin", "jelly"];

pub const MAX_TYPING_TEXT_LENGTH: usize = 32;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub user_id: String,
    #[serde(default)]
    pub configured: bool,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    #[serde(default)]
    pub page_font_family: Option<String>,
    #[serde(default)]
    pub theme: Option<serde_json::Value>,
    #[serde(default)]
    pub display_name_style: Option<DisplayNameStyle>,
    #[serde(default)]
    pub typing_emojis: Option<TypingEmojis>,
    #[serde(default)]
    pub typing_emoji_animation: Option<String>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub badge_settings: Option<BadgeSettings>,
    #[serde(default)]
    pub background_image_fit: Option<String>,
    #[serde(default)]
    pub profile_music: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "lenient_profile_blocks")]
    pub blocks: Vec<crate::ProfileBlock>,
    #[serde(default)]
    pub mobile_layout: Option<Vec<crate::ProfileMobileLayoutEntry>>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMemberProfile {
    #[serde(default)]
    pub space_id: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default)]
    pub background_image_fit: Option<String>,
    #[serde(default)]
    pub page_font_family: Option<String>,
    #[serde(default)]
    pub theme: Option<serde_json::Value>,
    #[serde(default)]
    pub display_name_style: Option<DisplayNameStyle>,
    #[serde(default)]
    pub typing_emojis: Option<TypingEmojis>,
    #[serde(default)]
    pub typing_emoji_animation: Option<String>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub badge_settings: Option<BadgeSettings>,
    #[serde(default)]
    pub profile_music: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "lenient_optional_profile_blocks")]
    pub blocks: Option<Vec<crate::ProfileBlock>>,
    #[serde(default)]
    pub mobile_layout: Option<Vec<crate::ProfileMobileLayoutEntry>>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMemberProfileSnapshot {
    #[serde(flatten)]
    pub profile: SpaceMemberProfile,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMemberProfileSaveResult {
    pub profile: SpaceMemberProfile,
    #[serde(default)]
    pub member: Option<SpaceMember>,
}

fn lenient_optional_profile_blocks<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<crate::ProfileBlock>>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value
        .filter(|value| !value.is_null())
        .as_ref()
        .map(crate::parse_profile_blocks))
}

fn lenient_profile_blocks<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<crate::ProfileBlock>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value
        .as_ref()
        .map(crate::parse_profile_blocks)
        .unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize)]
pub struct DefaultAvatar {
    #[serde(rename = "type")]
    pub avatar_type: u8,
    pub color: Option<String>,
}

impl User {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub theme_id: Option<String>,
    #[serde(default)]
    pub theme: Option<ApiTheme>,
    pub icon: Option<String>,
    pub owner_id: Option<String>,
    pub channels: Option<Vec<Channel>>,
    #[serde(default)]
    pub roles: Option<Vec<Role>>,
    #[serde(default)]
    pub members: Option<Vec<SpaceMember>>,
    #[serde(default)]
    pub expressions: Option<Vec<Expression>>,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub vanity_code: Option<String>,
    #[serde(default)]
    pub vanity_channel_id: Option<String>,
    #[serde(default)]
    pub system_channel_id: Option<String>,
    #[serde(default)]
    pub system_channel_flags: Option<u32>,
    #[serde(default)]
    pub verification_level: Option<u8>,
    #[serde(default)]
    pub default_notification_level: Option<u8>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub banner_color: Option<String>,
    #[serde(default)]
    pub invite_background: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub traits: Vec<SpaceTrait>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub links: Vec<SpaceLink>,
    #[serde(default)]
    pub show_links: Option<bool>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub game_ids: Vec<String>,
    #[serde(default)]
    pub rules_channel_id: Option<String>,
    #[serde(default)]
    pub rules_screening_enabled: Option<bool>,
    #[serde(default)]
    pub guide_banner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpaceTrait {
    pub text: String,
    #[serde(default)]
    pub emoji: Option<TypingEmoji>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpaceLink {
    pub url: String,
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl Space {
    pub fn shows_links(&self) -> bool {
        self.show_links != Some(false)
    }

    pub fn visible_links(&self) -> &[SpaceLink] {
        if self.shows_links() { &self.links } else { &[] }
    }

    pub fn is_nsfw(&self) -> bool {
        self.nsfw == Some(true)
    }

    pub fn flag_bits(&self) -> u64 {
        self.flags.as_ref().map_or(0, BitfieldValue::bits)
    }

    pub fn nsfw_locked_by_staff(&self) -> bool {
        self.is_nsfw() && self.flag_bits() & SPACE_FLAG_NSFW_LOCKED != 0
    }
}

pub const SPACE_FLAG_VERIFIED: u64 = 1;
pub const SPACE_FLAG_OFFICIAL: u64 = 1 << 1;
pub const SPACE_FLAG_ARCHIVED: u64 = 1 << 2;
pub const SPACE_FLAG_LOCKED: u64 = 1 << 3;
pub const SPACE_FLAG_NSFW: u64 = 1 << 4;
pub const SPACE_FLAG_LOCKDOWN: u64 = 1 << 5;
pub const SPACE_FLAG_PARTNERED: u64 = 1 << 6;
pub const SPACE_FLAG_DISCOVERABLE: u64 = 1 << 7;
pub const SPACE_FLAG_NSFW_LOCKED: u64 = 1 << 8;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceBan {
    pub space_id: String,
    pub user_id: String,
    #[serde(default)]
    pub user: Option<User>,
    pub banned_by_id: String,
    #[serde(default)]
    pub banned_by: Option<User>,
    #[serde(default)]
    pub reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceBanRemovePayload {
    pub space_id: String,
    pub user_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteDeletePayload {
    #[serde(default)]
    pub space_id: Option<String>,
    pub code: String,
}

impl Space {
    pub fn is_in_lockdown(&self) -> bool {
        self.flags
            .as_ref()
            .is_some_and(|flags| flags.bits() & SPACE_FLAG_LOCKDOWN != 0)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMember {
    #[serde(default)]
    pub space_id: Option<String>,
    pub user_id: String,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    #[serde(default)]
    pub display_name_style: Option<DisplayNameStyle>,
    #[serde(default)]
    pub typing_emojis: Option<TypingEmojis>,
    #[serde(default)]
    pub typing_emoji_animation: Option<String>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub roles: Option<Vec<MemberRole>>,
    #[serde(default)]
    pub equipped_cosmetics: Option<crate::EquippedCosmetics>,
    #[serde(default)]
    pub timeout_until: Option<String>,
    #[serde(default)]
    pub joined_at: Option<String>,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub flags: u64,
}

pub const MEMBER_FLAG_ONBOARDING_STARTED: u64 = 1 << 2;
pub const MEMBER_FLAG_ONBOARDING_COMPLETED: u64 = 1 << 3;
pub const MEMBER_FLAG_PENDING_RULES: u64 = 1 << 4;

impl SpaceMember {
    pub fn has_flag(&self, flag: u64) -> bool {
        self.flags & flag == flag
    }

    pub fn role_ids(&self) -> Vec<String> {
        self.roles
            .iter()
            .flatten()
            .map(|role| role.role_id.clone())
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberRoleChange {
    pub space_id: String,
    pub user_id: String,
    pub role_id: String,
}

pub(crate) fn bitfield_bits<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<u64, D::Error> {
    Ok(Option::<BitfieldValue>::deserialize(deserializer)?
        .map(|value| value.bits())
        .unwrap_or_default())
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageEmbed {
    #[serde(rename = "type", default)]
    pub embed_type: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<String>,
    pub timestamp: Option<f64>,
    pub author: Option<EmbedAuthor>,
    pub footer: Option<EmbedFooter>,
    pub spotify: Option<serde_json::Value>,
    pub youtube: Option<serde_json::Value>,
    pub apple: Option<serde_json::Value>,
    pub image: Option<String>,
    pub media: Option<String>,
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub spoiler: bool,
    #[serde(default)]
    pub nsfw: Option<bool>,
    pub post: Option<EmbedPost>,
    pub automod: Option<AutoModAlert>,
    pub original: Option<AttachmentOriginal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoModAlert {
    #[serde(default)]
    pub rule_id: String,
    #[serde(default)]
    pub rule_name: String,
    #[serde(default)]
    pub trigger_type: u8,
    #[serde(default)]
    pub source: String,
    pub channel_id: Option<String>,
    pub matched_keyword: Option<String>,
    #[serde(default)]
    pub blocked: bool,
    pub timeout_seconds: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedPost {
    pub id: String,
    pub author: Option<User>,
    pub content: Option<String>,
    #[serde(default)]
    pub attachments: Option<Vec<Attachment>>,
    #[serde(default)]
    pub hashtags: Option<Vec<Hashtag>>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Post {
    pub id: String,
    pub author_id: String,
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub attachments: Option<Vec<Attachment>>,
    #[serde(default)]
    pub hashtags: Option<Vec<Hashtag>>,
    #[serde(default)]
    pub embeds: Option<Vec<MessageEmbed>>,
    #[serde(default)]
    pub expressions: Option<Vec<Expression>>,
    #[serde(default)]
    pub like_count: Option<u32>,
    #[serde(default)]
    pub save_count: Option<u32>,
    #[serde(default)]
    pub share_count: Option<u32>,
    #[serde(default)]
    pub comment_count: Option<u32>,
    #[serde(default)]
    pub liked: Option<bool>,
    #[serde(default)]
    pub saved: Option<bool>,
    #[serde(default)]
    pub shared: Option<bool>,
    #[serde(default)]
    pub scheduled_for: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default)]
    pub nsfw_detected: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostComment {
    pub id: String,
    pub post_id: String,
    pub author_id: String,
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub embeds: Option<Vec<MessageEmbed>>,
    #[serde(default)]
    pub expression_ids: Option<Vec<String>>,
    #[serde(default)]
    pub expressions: Option<Vec<Expression>>,
    #[serde(default)]
    pub replied_to_id: Option<String>,
    #[serde(default)]
    pub edited: bool,
    pub created_at: String,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hashtag {
    pub id: String,
    pub tag: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteDetails {
    #[serde(rename = "type", deserialize_with = "deserialize_number_or_string")]
    pub invite_type: u8,
    pub code: String,
    pub space_id: Option<String>,
    pub space: Option<InviteSpace>,
    pub channel_id: Option<String>,
    pub user_id: Option<String>,
    pub user: Option<User>,
    pub inviter_id: Option<String>,
    pub inviter: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteSpace {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub members: Option<Vec<InviteSpaceMember>>,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub banner_color: Option<String>,
    #[serde(default)]
    pub invite_background: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub traits: Vec<SpaceTrait>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub links: Vec<SpaceLink>,
    #[serde(default)]
    pub show_links: Option<bool>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub game_ids: Vec<String>,
}

impl InviteSpace {
    pub fn visible_links(&self) -> &[SpaceLink] {
        if self.show_links != Some(false) {
            &self.links
        } else {
            &[]
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteSpaceMember {
    pub user_id: String,
}

pub const INVITE_TYPE_SPACE: u8 = 0;
pub const INVITE_TYPE_FRIEND: u8 = 1;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodedLink {
    #[serde(rename = "type", deserialize_with = "deserialize_number_or_string")]
    pub invite_type: u8,
    pub code: String,
    pub space: Option<CodedLinkSpace>,
    pub channel: Option<CodedLinkChannel>,
    pub user: Option<User>,
    pub inviter: Option<User>,
    pub approximate_member_count: Option<u64>,
    pub approximate_presence_count: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodedLinkSpace {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub banner_color: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodedLinkChannel {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedAuthor {
    pub name: String,
    pub url: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedFooter {
    pub text: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#override: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub space_id: Option<String>,
    pub color: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub allow: u64,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub deny: u64,
    #[serde(default)]
    pub mentionable: bool,
    #[serde(default)]
    pub hoist: bool,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub unicode_emoji: Option<String>,
    #[serde(default)]
    pub style: Option<RoleStyle>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageMember {
    pub nickname: Option<String>,
    #[serde(default)]
    pub display_name_style: Option<DisplayNameStyle>,
    #[serde(default)]
    pub roles: Option<Vec<MemberRole>>,
    #[serde(default)]
    pub equipped_cosmetics: Option<crate::EquippedCosmetics>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberRole {
    pub role_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub channel_type: ChannelType,
    pub space_id: Option<String>,
    pub name: Option<String>,
    pub topic: Option<String>,
    pub position: i32,
    pub parent_id: Option<String>,
    pub last_message_id: Option<String>,
    pub recipients: Option<Vec<User>>,
    #[serde(default)]
    pub owner_id: Option<String>,
    pub icon: Option<String>,
    #[serde(default)]
    pub icon_emoji_id: Option<String>,
    #[serde(default)]
    pub icon_emoji_name: Option<String>,
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub overwrites: Option<Vec<PermissionOverwrite>>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default)]
    pub rate_limit_per_user: Option<u32>,
    #[serde(default)]
    pub thread: Option<ThreadMetadata>,
}

impl Channel {
    pub fn rate_limit_seconds(&self) -> u32 {
        self.rate_limit_per_user.unwrap_or(0)
    }

    pub fn is_thread(&self) -> bool {
        matches!(
            self.channel_type,
            ChannelType::PublicThread | ChannelType::PrivateThread
        )
    }

    pub fn is_private_thread(&self) -> bool {
        self.channel_type == ChannelType::PrivateThread
    }

    pub fn thread_archived(&self) -> bool {
        self.thread.as_ref().is_some_and(|thread| thread.archived)
    }

    pub fn thread_locked(&self) -> bool {
        self.thread.as_ref().is_some_and(|thread| thread.locked)
    }

    pub fn thread_joined(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| thread.joined == Some(true))
    }

    pub fn is_forum(&self) -> bool {
        self.channel_type == ChannelType::Forum
    }

    pub fn applied_tag_ids(&self) -> &[String] {
        self.thread
            .as_ref()
            .map_or(&[], |thread| thread.applied_tag_ids.as_slice())
    }

    pub fn requires_tag(&self) -> bool {
        self.flags
            .as_ref()
            .is_some_and(|flags| flags.bits() & CHANNEL_FLAG_REQUIRE_TAG != 0)
    }

    pub fn is_pinned_post(&self) -> bool {
        self.flags
            .as_ref()
            .is_some_and(|flags| flags.bits() & CHANNEL_FLAG_PINNED != 0)
    }

    pub fn thread_message_count(&self) -> u32 {
        self.thread
            .as_ref()
            .map_or(0, |thread| thread.message_count)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMember {
    pub channel_id: String,
    pub user_id: String,
    #[serde(default)]
    pub user: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMetadata {
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub starter_message_id: Option<String>,
    pub archived: bool,
    #[serde(default)]
    pub archived_at: Option<String>,
    pub auto_archive_minutes: u32,
    pub locked: bool,
    pub invitable: bool,
    pub message_count: u32,
    pub member_count: u32,
    pub last_activity_at: String,
    #[serde(default)]
    pub joined: Option<bool>,
    #[serde(default)]
    pub applied_tag_ids: Vec<String>,
}

pub const FORUM_MAX_TAGS: usize = 20;
pub const FORUM_POST_MAX_TAGS: usize = 5;
pub const FORUM_TAG_NAME_MAX_LENGTH: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, serde::Serialize)]
#[serde(from = "u8", into = "u8")]
pub enum ForumSortOrder {
    #[default]
    LatestActivity,
    CreationDate,
}

impl From<u8> for ForumSortOrder {
    fn from(value: u8) -> Self {
        match value {
            1 => Self::CreationDate,
            _ => Self::LatestActivity,
        }
    }
}

impl From<ForumSortOrder> for u8 {
    fn from(value: ForumSortOrder) -> Self {
        match value {
            ForumSortOrder::LatestActivity => 0,
            ForumSortOrder::CreationDate => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, serde::Serialize)]
#[serde(from = "u8", into = "u8")]
pub enum ForumLayout {
    #[default]
    List,
    Gallery,
}

impl From<u8> for ForumLayout {
    fn from(value: u8) -> Self {
        match value {
            1 => Self::Gallery,
            _ => Self::List,
        }
    }
}

impl From<ForumLayout> for u8 {
    fn from(value: ForumLayout) -> Self {
        match value {
            ForumLayout::List => 0,
            ForumLayout::Gallery => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumTag {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub emoji_id: Option<String>,
    #[serde(default)]
    pub emoji_name: Option<String>,
    #[serde(default)]
    pub moderated: bool,
    #[serde(default)]
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Forum {
    pub channel_id: String,
    #[serde(default)]
    pub default_reaction_emoji_id: Option<String>,
    #[serde(default)]
    pub default_reaction_emoji_name: Option<String>,
    #[serde(default)]
    pub default_sort_order: ForumSortOrder,
    #[serde(default)]
    pub default_layout: ForumLayout,
    #[serde(default)]
    pub default_thread_rate_limit_per_user: u32,
    #[serde(default)]
    pub tags: Vec<ForumTag>,
}

impl Forum {
    pub fn sorted_tags(&self) -> Vec<ForumTag> {
        let mut tags = self.tags.clone();
        tags.sort_by_key(|tag| tag.position);
        tags
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageThreadSummary {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub message_count: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMembersUpdatePayload {
    pub thread_id: String,
    pub member_count: u32,
    #[serde(default)]
    pub added_user_ids: Vec<String>,
    #[serde(default)]
    pub removed_user_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum BitfieldValue {
    Text(String),
    Number(u64),
}

impl BitfieldValue {
    pub fn bits(&self) -> u64 {
        match self {
            Self::Text(text) => text.parse().unwrap_or(0),
            Self::Number(number) => *number,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionOverwrite {
    #[serde(default)]
    pub role_id: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub allow: u64,
    #[serde(default, deserialize_with = "bitfield_bits")]
    pub deny: u64,
}

pub const CHANNEL_FLAG_ROUNDED_ICON: u64 = 1;
pub const CHANNEL_FLAG_NSFW_LOCKED: u64 = 1 << 1;
pub const CHANNEL_FLAG_REQUIRE_TAG: u64 = 1 << 2;
pub const CHANNEL_FLAG_PINNED: u64 = 1 << 3;

impl Channel {
    pub fn is_direct_message(&self) -> bool {
        matches!(self.channel_type, ChannelType::Dm | ChannelType::GroupDm)
    }

    pub fn has_rounded_icon(&self) -> bool {
        self.flags
            .as_ref()
            .is_some_and(|flags| flags.bits() & CHANNEL_FLAG_ROUNDED_ICON != 0)
    }

    pub fn nsfw_locked_by_staff(&self) -> bool {
        self.nsfw == Some(true)
            && self
                .flags
                .as_ref()
                .is_some_and(|flags| flags.bits() & CHANNEL_FLAG_NSFW_LOCKED != 0)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDeletePayload {
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "u8")]
pub enum ChannelType {
    Text,
    Voice,
    Category,
    Dm,
    GroupDm,
    PublicThread,
    PrivateThread,
    Forum,
    Unknown(u8),
}

impl From<u8> for ChannelType {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Text,
            1 => Self::Voice,
            2 => Self::Category,
            3 => Self::Dm,
            4 => Self::GroupDm,
            5 => Self::PublicThread,
            6 => Self::PrivateThread,
            7 => Self::Forum,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub content: Option<String>,
    pub created_at: String,
    pub author_id: Option<String>,
    pub author: Option<User>,
    #[serde(default)]
    pub member: Option<MessageMember>,
    pub replied_to_id: Option<String>,
    #[serde(default)]
    pub replied_to: Option<Box<Message>>,
    #[serde(rename = "type", default)]
    pub message_type: u8,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub embeds: Option<Vec<MessageEmbed>>,
    #[serde(default)]
    pub coded_links: Option<Vec<CodedLink>>,
    #[serde(default)]
    pub expressions: Option<Vec<Expression>>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub reactions: Vec<MessageReaction>,
    #[serde(default)]
    pub mentions: Vec<MessageMention>,
    pub edited: bool,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub nonce: Option<String>,
    #[serde(default)]
    pub channel: Option<MessageChannel>,
    #[serde(default)]
    pub thread: Option<MessageThreadSummary>,
}

impl Message {
    pub fn is_ephemeral(&self) -> bool {
        self.flags.as_ref().map_or(0, BitfieldValue::bits) & MESSAGE_FLAG_EPHEMERAL != 0
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageChannel {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub parent: Option<Box<MessageChannel>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentOriginal {
    pub filename: String,
    pub size: u64,
    pub content_type: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub filename: String,
    pub size: u64,
    pub content_type: String,
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(default)]
    pub spoiler: bool,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default)]
    pub nsfw_status: Option<String>,
    #[serde(default)]
    pub original: Option<AttachmentOriginal>,
}

impl Attachment {
    pub fn download_url(&self) -> &str {
        self.original
            .as_ref()
            .map_or(&self.url, |original| &original.url)
    }

    pub fn download_name(&self) -> &str {
        self.original
            .as_ref()
            .map_or(&self.filename, |original| &original.filename)
    }

    pub fn download_size(&self) -> u64 {
        self.original
            .as_ref()
            .map_or(self.size, |original| original.size)
    }

    pub fn is_nsfw(&self) -> bool {
        self.nsfw == Some(true)
    }

    pub fn nsfw_status(&self) -> Option<&str> {
        self.nsfw_status.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReaction {
    pub emoji: ReactionEmoji,
    pub count: u32,
    pub me: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type")]
pub enum ReactionEmoji {
    #[serde(rename = "unicode")]
    Unicode { value: String },
    #[serde(rename = "expression")]
    Expression { expression: Expression },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expression {
    pub id: String,
    #[serde(rename = "type", default)]
    pub expression_type: u8,
    pub name: String,
    pub asset_hash: String,
    pub author_id: Option<String>,
    pub space_id: Option<String>,
    pub animated: bool,
    #[serde(flatten)]
    pub details: Box<ExpressionDetails>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpressionDetails {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub volume: Option<serde_json::Number>,
    #[serde(default)]
    pub emoji_id: Option<String>,
    #[serde(default)]
    pub emoji_name: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

impl Expression {
    pub fn sound_volume(&self) -> f32 {
        self.details
            .volume
            .as_ref()
            .and_then(serde_json::Number::as_f64)
            .map_or(1.0, |volume| volume.clamp(0.0, 1.0) as f32)
    }
}

pub const EXPRESSION_TYPE_EMOJI: u8 = 0;
pub const EXPRESSION_TYPE_STICKER: u8 = 1;
pub const EXPRESSION_TYPE_SOUND: u8 = 2;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceChannelEffectSound {
    pub id: String,
    pub name: String,
    pub asset_hash: String,
    #[serde(default)]
    pub volume: Option<f32>,
    #[serde(default)]
    pub emoji_id: Option<String>,
    #[serde(default)]
    pub emoji_name: Option<String>,
}

impl VoiceChannelEffectSound {
    pub fn clamped_volume(&self) -> f32 {
        self.volume.unwrap_or(1.0).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceChannelEffectSendPayload {
    pub channel_id: String,
    #[serde(default)]
    pub space_id: Option<String>,
    pub user_id: String,
    pub sound: VoiceChannelEffectSound,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpressionDeletePayload {
    pub id: String,
    #[serde(default)]
    pub space_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionAddPayload {
    pub channel_id: String,
    pub message_id: String,
    pub user_id: String,
    pub emoji: ReactionEmoji,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionRemovePayload {
    pub channel_id: String,
    pub message_id: String,
    pub user_id: String,
    pub emoji: ReactionEmoji,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionRemoveEmojiPayload {
    pub channel_id: String,
    pub message_id: String,
    pub emoji: ReactionEmoji,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionRemoveAllPayload {
    pub channel_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDeletePayload {
    pub id: String,
    pub channel_id: String,
}
