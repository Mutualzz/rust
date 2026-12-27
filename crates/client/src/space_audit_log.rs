use std::collections::HashMap;

use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::User;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

pub const SPACE_AUDIT_LOG_ACTIONS: [&str; 49] = [
    "space.update",
    "channel.create",
    "channel.update",
    "channel.delete",
    "channel.overwrite_update",
    "channel.overwrite_delete",
    "thread.update",
    "role.create",
    "role.update",
    "role.delete",
    "member.role_add",
    "member.role_remove",
    "member.kick",
    "member.ban",
    "member.unban",
    "member.voice_update",
    "member.timeout",
    "member.timeout_remove",
    "invite.create",
    "invite.update",
    "invite.delete",
    "expression.create",
    "expression.update",
    "expression.delete",
    "message.delete",
    "message.pin",
    "message.unpin",
    "theme.create",
    "theme.update",
    "theme.delete",
    "bridge.create",
    "bridge.update",
    "bridge.delete",
    "bridge.token_rotate",
    "bridge.player_kick",
    "bridge.player_ban",
    "bridge.player_unban",
    "onboarding.update",
    "guide.update",
    "rules.update",
    "event.create",
    "event.update",
    "event.delete",
    "automod.rule_create",
    "automod.rule_update",
    "automod.rule_delete",
    "automod.block_message",
    "automod.alert",
    "automod.timeout",
];

pub const BRIDGE_CHANGE_KEYS: [&str; 6] = [
    "settings",
    "server",
    "discord_bind",
    "discord_unbind",
    "voice_bind",
    "voice_unbind",
];

const PERMISSION_FLAGS: [(&str, u32); 54] = [
    ("Administrator", 0),
    ("ManageSpace", 1),
    ("ManageChannels", 2),
    ("ManageRoles", 3),
    ("ManageWebhooks", 4),
    ("ManageExpressions", 5),
    ("CreateExpressions", 6),
    ("ViewAuditLog", 7),
    ("ViewSpaceInsights", 8),
    ("KickMembers", 9),
    ("BanMembers", 10),
    ("ModerateMembers", 11),
    ("MuteMembers", 12),
    ("DeafenMembers", 13),
    ("MoveMembers", 14),
    ("ManageNicknames", 15),
    ("CreateInvites", 16),
    ("ViewChannel", 17),
    ("SendMessages", 18),
    ("ReadMessageHistory", 19),
    ("ManageMessages", 20),
    ("PinMessages", 21),
    ("EmbedLinks", 22),
    ("AttachFiles", 23),
    ("SendTTSMessages", 24),
    ("SendVoiceMessages", 25),
    ("SendPolls", 26),
    ("BypassSlowmode", 27),
    ("MentionEveryone", 28),
    ("AddReactions", 29),
    ("ManageThreads", 30),
    ("CreatePublicThreads", 31),
    ("CreatePrivateThreads", 32),
    ("SendMessagesInThreads", 33),
    ("UseExternalEmojis", 34),
    ("UseExternalStickers", 35),
    ("UseExternalSounds", 36),
    ("UseExternalApps", 37),
    ("Connect", 38),
    ("Speak", 39),
    ("Stream", 40),
    ("UseVAD", 41),
    ("PrioritySpeaker", 42),
    ("RequestToSpeak", 43),
    ("UseSoundboard", 44),
    ("UseEmbeddedActivities", 45),
    ("ChangeNickname", 46),
    ("UseApplicationCommands", 47),
    ("ManageEvents", 48),
    ("CreateEvents", 49),
    ("ManageMinecraftBridge", 50),
    ("KickMinecraftPlayers", 51),
    ("BanMinecraftPlayers", 52),
    ("ManageMinecraftInventories", 53),
];

const SUCCESS_ACTIONS: [&str; 13] = [
    "channel.create",
    "role.create",
    "member.role_add",
    "member.unban",
    "member.timeout_remove",
    "invite.create",
    "expression.create",
    "message.pin",
    "theme.create",
    "bridge.create",
    "bridge.player_unban",
    "event.create",
    "automod.rule_create",
];

const DANGER_ACTIONS: [&str; 19] = [
    "channel.delete",
    "channel.overwrite_delete",
    "role.delete",
    "member.role_remove",
    "member.kick",
    "member.ban",
    "member.timeout",
    "invite.delete",
    "expression.delete",
    "message.delete",
    "message.unpin",
    "theme.delete",
    "bridge.delete",
    "bridge.player_kick",
    "bridge.player_ban",
    "event.delete",
    "automod.rule_delete",
    "automod.block_message",
    "automod.timeout",
];

const HIDDEN_CHANGE_KEYS: [&str; 4] = [
    "emojiId",
    "defaultReactionEmojiId",
    "vanityUses",
    "position",
];
const CHANNEL_VALUE_KEYS: [&str; 5] = [
    "parentId",
    "vanityChannelId",
    "systemChannelId",
    "rulesChannelId",
    "channelId",
];
const DATE_VALUE_KEYS: [&str; 4] = ["expiresAt", "timeoutUntil", "startsAt", "endsAt"];
const PERMISSION_VALUE_KEYS: [&str; 2] = ["allow", "deny"];
const SECONDS_VALUE_KEYS: [&str; 2] = ["rateLimitPerUser", "defaultThreadRateLimitPerUser"];
const SUMMARY_KEYS: [&str; 13] = [
    "gameIds",
    "appliedTagIds",
    "icon",
    "backgroundImage",
    "wallpaper",
    "themeId",
    "mode",
    "welcomeAuthorId",
    "welcomeMessage",
    "recurrence",
    "image",
    "triggerMetadata",
    "actions",
];
const MAX_VALUE_LENGTH: usize = 120;
const DATE_FORMAT: &str = "MMM D, YYYY h:mm A";
const CHANNEL_TYPE_TEXT: i64 = 0;
const CHANNEL_TYPE_VOICE: i64 = 1;
const CHANNEL_TYPE_CATEGORY: i64 = 2;
const CHANNEL_TYPE_PUBLIC_THREAD: i64 = 5;
const CHANNEL_TYPE_PRIVATE_THREAD: i64 = 6;
const CHANNEL_TYPE_FORUM: i64 = 7;
const FORUM_SORT_CREATION_DATE: i64 = 1;
const FORUM_LAYOUT_GALLERY: i64 = 1;
const EXPRESSION_TYPE_STICKER: i64 = 1;
const EXPRESSION_TYPE_SOUND: i64 = 2;
const DURATION_UNITS: [(&str, i64); 4] = [
    ("days", 86_400),
    ("hours", 3_600),
    ("minutes", 60),
    ("seconds", 1),
];

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpaceAuditLogChange {
    pub key: String,
    #[serde(default, deserialize_with = "present")]
    pub old: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    pub new: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceAuditLogEntry {
    pub id: String,
    pub actor_id: Option<String>,
    pub action: String,
    pub target_id: Option<String>,
    #[serde(default)]
    pub changes: Vec<SpaceAuditLogChange>,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    pub reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceAuditLogPage {
    pub entries: Vec<SpaceAuditLogEntry>,
    #[serde(default)]
    pub users: Vec<User>,
    #[serde(default)]
    pub has_more: bool,
}

impl SpaceAuditLogPage {
    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| self.entries.last().map(|entry| entry.id.clone()))
            .flatten()
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct SpaceAuditLogFilters {
    pub user_id: Option<String>,
    pub action: Option<String>,
}

impl SpaceAuditLogFilters {
    pub fn params(&self, before: Option<&str>) -> Vec<(&'static str, String)> {
        let mut params = Vec::new();
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        if let Some(user_id) = &self.user_id {
            params.push(("userId", user_id.clone()));
        }
        if let Some(action) = &self.action {
            params.push(("action", action.clone()));
        }
        params
    }

    pub fn is_filtered(&self) -> bool {
        self.user_id.is_some() || self.action.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditTone {
    Success,
    Danger,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditChangeDisplay {
    Summary(String),
    Diff {
        old: Option<String>,
        new: Option<String>,
    },
    Permissions {
        added: Vec<String>,
        removed: Vec<String>,
    },
}

pub struct AuditNames<'a> {
    pub users: &'a HashMap<String, User>,
    pub channels: &'a HashMap<String, String>,
    pub roles: &'a HashMap<String, String>,
}

pub fn audit_tone(action: &str) -> AuditTone {
    if SUCCESS_ACTIONS.contains(&action) {
        AuditTone::Success
    } else if DANGER_ACTIONS.contains(&action) {
        AuditTone::Danger
    } else {
        AuditTone::Neutral
    }
}

pub fn is_automod_actor(entry: &SpaceAuditLogEntry) -> bool {
    entry.actor_id.is_none() && audit_category(&entry.action) == "automod"
}

pub fn audit_category(action: &str) -> &str {
    action.split('.').next().unwrap_or(action)
}

pub fn user_label(user: &User) -> String {
    user.global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user.username.clone())
}

fn translate_or(key: &str, fallback: String) -> String {
    let text = t(key);
    let bare_key = key.split_once(':').map_or(key, |(_namespace, rest)| rest);
    if text == bare_key { fallback } else { text }
}

fn humanize_key(key: &str) -> String {
    let mut output = String::new();
    let mut previous: Option<char> = None;
    for character in key.chars() {
        if character == '_' {
            output.push(' ');
        } else {
            if character.is_ascii_uppercase()
                && previous
                    .is_some_and(|before| before.is_ascii_lowercase() || before.is_ascii_digit())
            {
                output.push(' ');
            }
            output.push(character);
        }
        previous = Some(character);
    }
    let mut characters = output.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => output,
    }
}

fn metadata_string(entry: &SpaceAuditLogEntry, key: &str) -> Option<String> {
    entry
        .metadata
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn change_name(entry: &SpaceAuditLogEntry) -> Option<String> {
    let change = entry.changes.iter().find(|change| change.key == "name")?;
    change
        .new
        .as_ref()
        .or(change.old.as_ref())
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn metadata_number(entry: &SpaceAuditLogEntry, key: &str) -> Option<i64> {
    entry.metadata.get(key).and_then(Value::as_i64)
}

fn metadata_truthy(entry: &SpaceAuditLogEntry, key: &str) -> bool {
    match entry.metadata.get(key) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Null) | None => false,
        Some(Value::String(value)) => !value.is_empty(),
        Some(Value::Number(value)) => value.as_f64() != Some(0.0),
        Some(_) => true,
    }
}

pub fn sentence_key(entry: &SpaceAuditLogEntry) -> String {
    let action = entry.action.as_str();
    if action == "member.voice_update" {
        if metadata_truthy(entry, "movedToChannelId") {
            return "member.voice_move".to_owned();
        }
        if metadata_truthy(entry, "disconnected") {
            return "member.voice_disconnect".to_owned();
        }
    }
    if action == "invite.delete" && metadata_truthy(entry, "all") {
        return "invite.delete_all".to_owned();
    }
    if action == "channel.delete" && metadata_truthy(entry, "thread") {
        return "channel.delete_thread".to_owned();
    }
    if action.starts_with("expression.") {
        let type_name = match metadata_number(entry, "type") {
            Some(EXPRESSION_TYPE_STICKER) => "sticker",
            Some(EXPRESSION_TYPE_SOUND) => "sound",
            _ => "emoji",
        };
        return format!("{action}_{type_name}");
    }
    action.to_owned()
}

fn lookup_user(names: &AuditNames, user_id: Option<&str>) -> Option<String> {
    user_id
        .and_then(|user_id| names.users.get(user_id))
        .map(user_label)
}

fn lookup(map: &HashMap<String, String>, id: Option<&str>) -> Option<String> {
    id.and_then(|id| map.get(id)).cloned()
}

pub fn sentence_text(entry: &SpaceAuditLogEntry, names: &AuditNames) -> String {
    let action = entry.action.as_str();
    let category = audit_category(action);
    let target_id = entry.target_id.as_deref();

    let target = match category {
        "channel" | "thread" => lookup(names.channels, target_id)
            .or_else(|| metadata_string(entry, "name"))
            .or_else(|| change_name(entry)),
        "role" => lookup(names.roles, target_id)
            .or_else(|| metadata_string(entry, "name"))
            .or_else(|| change_name(entry)),
        "member" => lookup_user(names, target_id),
        "invite" => entry.target_id.clone(),
        "expression" | "theme" => metadata_string(entry, "name").or_else(|| change_name(entry)),
        "message" => lookup_user(names, metadata_string(entry, "authorId").as_deref()),
        "bridge" => metadata_string(entry, "minecraftName").or_else(|| entry.target_id.clone()),
        "event" => metadata_string(entry, "name").or_else(|| change_name(entry)),
        "automod" if action.starts_with("automod.rule_") => {
            metadata_string(entry, "name").or_else(|| change_name(entry))
        }
        "automod" => lookup_user(names, target_id),
        _ => None,
    };

    let role = matches!(action, "member.role_add" | "member.role_remove")
        .then(|| {
            lookup(names.roles, metadata_string(entry, "roleId").as_deref())
                .or_else(|| metadata_string(entry, "roleName"))
        })
        .flatten();

    let channel = match category {
        "message" => lookup(
            names.channels,
            metadata_string(entry, "channelId").as_deref(),
        ),
        "automod" if !action.starts_with("automod.rule_") => lookup(
            names.channels,
            metadata_string(entry, "channelId").as_deref(),
        ),
        _ if action == "member.voice_update" => lookup(
            names.channels,
            metadata_string(entry, "movedToChannelId").as_deref(),
        ),
        _ => None,
    };

    let subject = matches!(
        action,
        "channel.overwrite_update" | "channel.overwrite_delete"
    )
    .then(|| {
        let overwrite_target = metadata_string(entry, "overwriteTargetId");
        if metadata_string(entry, "targetType").as_deref() == Some("member") {
            lookup_user(names, overwrite_target.as_deref())
        } else {
            lookup(names.roles, overwrite_target.as_deref())
        }
    })
    .flatten()
    .or_else(|| {
        (category == "automod" && !action.starts_with("automod.rule_"))
            .then(|| metadata_string(entry, "name").or_else(|| change_name(entry)))
            .flatten()
    });

    let unknown = t("space:auditLog.unknown");
    let actor = if is_automod_actor(entry) {
        t("space:automod.name")
    } else {
        lookup_user(names, entry.actor_id.as_deref()).unwrap_or_else(|| unknown.clone())
    };
    let target = target.unwrap_or_else(|| unknown.clone());
    let subject = subject.unwrap_or_else(|| unknown.clone());
    let role = role.unwrap_or_else(|| unknown.clone());
    let channel = channel.unwrap_or(unknown);
    let count = metadata_number(entry, "count").unwrap_or(0);

    t_args(
        &format!("space:auditLog.actions.{}", sentence_key(entry)),
        &[
            ("actor", &actor),
            ("target", &target),
            ("subject", &subject),
            ("role", &role),
            ("channel", &channel),
            ("count", &count),
        ],
    )
}

pub fn bridge_change_text(entry: &SpaceAuditLogEntry) -> Option<String> {
    let change = entry.metadata.get("change").and_then(Value::as_str)?;
    BRIDGE_CHANGE_KEYS
        .contains(&change)
        .then(|| t(&format!("space:auditLog.bridgeChanges.{change}")))
}

pub fn change_key_label(key: &str) -> String {
    translate_or(
        &format!("space:auditLog.changeKeys.{key}"),
        humanize_key(key),
    )
}

fn truncate(text: String) -> String {
    if text.chars().count() > MAX_VALUE_LENGTH {
        let mut shortened: String = text.chars().take(MAX_VALUE_LENGTH - 1).collect();
        shortened.push('…');
        shortened
    } else {
        text
    }
}

fn format_duration(total_seconds: i64) -> String {
    if total_seconds <= 0 {
        return t("space:channels.slowmodeOff");
    }
    let (unit, seconds) = DURATION_UNITS
        .iter()
        .find(|(_unit, seconds)| total_seconds % seconds == 0)
        .copied()
        .unwrap_or(("seconds", 1));
    t_count(
        &format!("common:duration.{unit}"),
        total_seconds / seconds,
        &[],
    )
}

fn is_complex(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Object(_)) => true,
        Some(Value::Array(items)) => items
            .iter()
            .any(|item| matches!(item, Value::Object(_) | Value::Array(_))),
        _ => false,
    }
}

fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn format_date_value(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|instant| {
            crate::date_format::format_date(DATE_FORMAT, &instant.with_timezone(&chrono::Local))
        })
        .unwrap_or_else(|_| value.to_owned())
}

fn format_value(key: &str, action: &str, value: &Value, names: &AuditNames) -> String {
    match value {
        Value::Null => return t("space:auditLog.none"),
        Value::String(text) if text.is_empty() => return t("space:auditLog.none"),
        Value::Bool(flag) => {
            return t(if *flag {
                "space:auditLog.yes"
            } else {
                "space:auditLog.no"
            });
        }
        _ => {}
    }
    let number = value.as_i64();
    let text = value.as_str();

    if key == "type" && action.starts_with("channel.") {
        let type_key = match number {
            Some(CHANNEL_TYPE_TEXT) => Some("space:channels.create.text"),
            Some(CHANNEL_TYPE_VOICE) => Some("space:channels.create.voice"),
            Some(CHANNEL_TYPE_CATEGORY) => Some("space:auditLog.values.category"),
            Some(CHANNEL_TYPE_PUBLIC_THREAD | CHANNEL_TYPE_PRIVATE_THREAD) => {
                Some("space:auditLog.values.thread")
            }
            Some(CHANNEL_TYPE_FORUM) => Some("space:channels.create.forum"),
            _ => None,
        };
        if let Some(type_key) = type_key {
            return t(type_key);
        }
    }
    if key == "type" && action.starts_with("theme.") {
        match text {
            Some("light") => return t("space:auditLog.values.light"),
            Some("dark") => return t("space:auditLog.values.dark"),
            _ => {}
        }
    }
    if key == "style" && action.starts_with("theme.") {
        match text {
            Some("normal") => return t("common:colorPicker.solid"),
            Some("gradient") => return t("common:colorPicker.gradient"),
            _ => {}
        }
    }
    if action.starts_with("event.")
        && let Some(event_value) = number
    {
        if key == "entityType" {
            return t(
                if event_value == i64::from(crate::space_events::SPACE_EVENT_ENTITY_VOICE) {
                    "space:events.editor.voiceChannel"
                } else {
                    "space:events.editor.somewhereElse"
                },
            );
        }
        if key == "status" {
            let status_key = match u8::try_from(event_value).unwrap_or(0) {
                crate::space_events::SPACE_EVENT_STATUS_SCHEDULED => {
                    Some("space:auditLog.values.eventScheduled")
                }
                crate::space_events::SPACE_EVENT_STATUS_ACTIVE => {
                    Some("space:auditLog.values.eventLive")
                }
                crate::space_events::SPACE_EVENT_STATUS_COMPLETED => {
                    Some("space:auditLog.values.eventEnded")
                }
                crate::space_events::SPACE_EVENT_STATUS_CANCELED => {
                    Some("space:auditLog.values.eventCanceled")
                }
                _ => None,
            };
            if let Some(status_key) = status_key {
                return t(status_key);
            }
        }
    }
    if key == "defaultSortOrder"
        && let Some(order) = number
    {
        return t(if order == FORUM_SORT_CREATION_DATE {
            "chat:forum.sortCreationDate"
        } else {
            "chat:forum.sortLatestActivity"
        });
    }
    if key == "defaultLayout"
        && let Some(layout) = number
    {
        return t(if layout == FORUM_LAYOUT_GALLERY {
            "chat:forum.layoutGallery"
        } else {
            "chat:forum.layoutList"
        });
    }
    if SECONDS_VALUE_KEYS.contains(&key)
        && let Some(seconds) = number
    {
        return format_duration(seconds);
    }
    if key == "autoArchiveMinutes"
        && let Some(minutes) = number
    {
        return format_duration(minutes * 60);
    }
    if key == "verificationLevel"
        && let Some(level) = number
    {
        let level_key = match level as u8 {
            crate::permissions::VERIFICATION_LEVEL_NONE => Some("none"),
            crate::permissions::VERIFICATION_LEVEL_VERIFIED_EMAIL => Some("verifiedEmail"),
            crate::permissions::VERIFICATION_LEVEL_ACCOUNT_AGE => Some("accountAge"),
            crate::permissions::VERIFICATION_LEVEL_MEMBER_AGE => Some("memberAge"),
            _ => None,
        };
        if let Some(level_key) = level_key {
            return t(&format!("space:safety.levels.{level_key}.title"));
        }
    }
    if key == "defaultNotificationLevel"
        && let Some(level) = number
    {
        return if level as u8 == crate::state::NOTIFICATION_LEVEL_ALL {
            t("space:defaultNotifications.all")
        } else {
            t("space:defaultNotifications.mentions")
        };
    }
    if key == "systemChannelFlags"
        && let Some(flags) = number
    {
        let flags = Some(flags as u32);
        let off_labels: Vec<String> = [
            (
                crate::system_channel::SUPPRESS_JOIN_NOTIFICATIONS,
                "space:auditLog.values.joinMessagesOff",
            ),
            (
                crate::system_channel::SUPPRESS_JOIN_NOTIFICATION_REPLIES,
                "space:auditLog.values.waveButtonOff",
            ),
        ]
        .into_iter()
        .filter(|(flag, _key)| crate::system_channel::has_system_channel_flag(flags, *flag))
        .map(|(_flag, label_key)| t(label_key))
        .collect();
        return if off_labels.is_empty() {
            t("space:auditLog.none")
        } else {
            off_labels.join(", ")
        };
    }
    if key == "volume"
        && let Some(volume) = value.as_f64()
        && volume <= 1.0
    {
        return format!("{}%", (volume * 100.0).round() as i64);
    }
    if CHANNEL_VALUE_KEYS.contains(&key)
        && let Some(channel_id) = text
    {
        return names
            .channels
            .get(channel_id)
            .cloned()
            .unwrap_or_else(|| channel_id.to_owned());
    }
    if DATE_VALUE_KEYS.contains(&key)
        && let Some(date) = text
    {
        return format_date_value(date);
    }
    if let Value::Array(items) = value {
        if items.is_empty() {
            return t("space:auditLog.none");
        }
        return truncate(items.iter().map(scalar_text).collect::<Vec<_>>().join(", "));
    }
    truncate(scalar_text(value))
}

fn to_bits(value: Option<&Value>) -> u64 {
    match value {
        Some(Value::String(text)) => text.parse().unwrap_or(0),
        Some(Value::Number(number)) => number.as_u64().unwrap_or(0),
        _ => 0,
    }
}

pub fn permission_changes(old: Option<&Value>, new: Option<&Value>) -> (Vec<String>, Vec<String>) {
    let old_bits = to_bits(old);
    let new_bits = to_bits(new);
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for (flag, shift) in PERMISSION_FLAGS {
        let bit = 1u64 << shift;
        let had_flag = old_bits & bit == bit;
        let has_flag = new_bits & bit == bit;
        if had_flag == has_flag {
            continue;
        }
        let label = translate_or(
            &format!("space:roles.permissions.flags.{flag}.label"),
            humanize_key(flag),
        );
        if has_flag {
            added.push(label);
        } else {
            removed.push(label);
        }
    }
    (added, removed)
}

pub fn describe_change(
    change: &SpaceAuditLogChange,
    action: &str,
    names: &AuditNames,
) -> Option<AuditChangeDisplay> {
    let key = change.key.as_str();
    if HIDDEN_CHANGE_KEYS.contains(&key) {
        return None;
    }
    if key == "type" && action.starts_with("expression.") {
        return None;
    }
    if PERMISSION_VALUE_KEYS.contains(&key) {
        let (added, removed) = permission_changes(change.old.as_ref(), change.new.as_ref());
        if added.is_empty() && removed.is_empty() {
            return None;
        }
        return Some(AuditChangeDisplay::Permissions { added, removed });
    }
    let has_old = change.old.is_some();
    let has_new = change.new.is_some();
    if SUMMARY_KEYS.contains(&key)
        || is_complex(change.old.as_ref())
        || is_complex(change.new.as_ref())
    {
        let text = if has_old && has_new {
            t("space:auditLog.changed")
        } else if has_new {
            t("space:auditLog.set")
        } else {
            t("space:auditLog.removed")
        };
        return Some(AuditChangeDisplay::Summary(text));
    }
    Some(AuditChangeDisplay::Diff {
        old: change
            .old
            .as_ref()
            .map(|value| format_value(key, action, value, names)),
        new: change
            .new
            .as_ref()
            .map(|value| format_value(key, action, value, names)),
    })
}

pub fn visible_changes(
    entry: &SpaceAuditLogEntry,
    names: &AuditNames,
) -> Vec<(String, AuditChangeDisplay)> {
    entry
        .changes
        .iter()
        .filter_map(|change| {
            describe_change(change, &entry.action, names)
                .map(|display| (change_key_label(&change.key), display))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(value: Value) -> SpaceAuditLogEntry {
        serde_json::from_value(value).expect("entry")
    }

    fn user(id: &str, username: &str, global_name: Option<&str>) -> User {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "username": username,
            "globalName": global_name,
            "avatar": null,
            "defaultAvatar": null,
        }))
        .expect("user")
    }

    fn with_names<Output>(run: impl FnOnce(&AuditNames) -> Output) -> Output {
        let users = HashMap::from([
            ("1".to_owned(), user("1", "azrael", Some("Azrael"))),
            ("2".to_owned(), user("2", "mia", None)),
        ]);
        let channels = HashMap::from([("10".to_owned(), "general".to_owned())]);
        let roles = HashMap::from([("20".to_owned(), "Mods".to_owned())]);
        run(&AuditNames {
            users: &users,
            channels: &channels,
            roles: &roles,
        })
    }

    #[test]
    fn missing_values_differ_from_null_values() {
        let change: SpaceAuditLogChange =
            serde_json::from_value(serde_json::json!({ "key": "topic", "new": null }))
                .expect("change");
        assert!(change.old.is_none());
        assert_eq!(change.new, Some(Value::Null));
    }

    #[test]
    fn sentence_keys_pick_the_matching_variant() {
        let base = |action: &str, metadata: Value| {
            entry(serde_json::json!({
                "id": "1", "actorId": "1", "action": action, "targetId": null,
                "metadata": metadata, "reason": null, "createdAt": "2026-12-20T00:00:00.000Z",
            }))
        };
        assert_eq!(
            sentence_key(&base(
                "member.voice_update",
                serde_json::json!({ "movedToChannelId": "10" })
            )),
            "member.voice_move"
        );
        assert_eq!(
            sentence_key(&base(
                "member.voice_update",
                serde_json::json!({ "disconnected": true })
            )),
            "member.voice_disconnect"
        );
        assert_eq!(
            sentence_key(&base(
                "invite.delete",
                serde_json::json!({ "all": true, "count": 3 })
            )),
            "invite.delete_all"
        );
        assert_eq!(
            sentence_key(&base(
                "channel.delete",
                serde_json::json!({ "thread": true })
            )),
            "channel.delete_thread"
        );
        assert_eq!(
            sentence_key(&base("expression.create", serde_json::json!({ "type": 1 }))),
            "expression.create_sticker"
        );
        assert_eq!(
            sentence_key(&base("expression.delete", serde_json::json!({}))),
            "expression.delete_emoji"
        );
    }

    #[test]
    fn sentences_use_live_names_then_saved_names() {
        with_names(|names| {
            let role_add = entry(serde_json::json!({
                "id": "1", "actorId": "1", "action": "member.role_add", "targetId": "2",
                "metadata": { "roleId": "20", "roleName": "Old Name" },
                "reason": null, "createdAt": "2026-12-20T00:00:00.000Z",
            }));
            assert_eq!(
                sentence_text(&role_add, names),
                "<bold>Azrael</bold> gave <bold>mia</bold> the role <bold>Mods</bold>"
            );
            let deleted_role = entry(serde_json::json!({
                "id": "2", "actorId": null, "action": "role.delete", "targetId": "99",
                "metadata": { "name": "Event Team" },
                "reason": null, "createdAt": "2026-12-20T00:00:00.000Z",
            }));
            assert_eq!(
                sentence_text(&deleted_role, names),
                "<bold>Unknown</bold> deleted the role <bold>Event Team</bold>"
            );
        });
    }

    #[test]
    fn values_read_as_names_and_durations() {
        with_names(|names| {
            let diff = |key: &str, action: &str, old: Value, new: Value| {
                describe_change(
                    &SpaceAuditLogChange {
                        key: key.to_owned(),
                        old: Some(old),
                        new: Some(new),
                    },
                    action,
                    names,
                )
            };
            assert_eq!(
                diff(
                    "type",
                    "channel.update",
                    serde_json::json!(0),
                    serde_json::json!(7)
                ),
                Some(AuditChangeDisplay::Diff {
                    old: Some("Text Channel".to_owned()),
                    new: Some("Forum".to_owned()),
                })
            );
            assert_eq!(
                diff(
                    "rateLimitPerUser",
                    "channel.update",
                    serde_json::json!(0),
                    serde_json::json!(10)
                ),
                Some(AuditChangeDisplay::Diff {
                    old: Some("Off".to_owned()),
                    new: Some("10 Seconds".to_owned()),
                })
            );
            assert_eq!(
                diff(
                    "autoArchiveMinutes",
                    "thread.update",
                    serde_json::json!(1440),
                    serde_json::json!(4320)
                ),
                Some(AuditChangeDisplay::Diff {
                    old: Some("1 Day".to_owned()),
                    new: Some("3 Days".to_owned()),
                })
            );
            assert_eq!(
                diff(
                    "parentId",
                    "channel.update",
                    Value::Null,
                    serde_json::json!("10")
                ),
                Some(AuditChangeDisplay::Diff {
                    old: Some("None".to_owned()),
                    new: Some("general".to_owned()),
                })
            );
            assert_eq!(
                diff(
                    "colors",
                    "theme.update",
                    serde_json::json!({ "a": 1 }),
                    serde_json::json!({ "a": 2 })
                ),
                Some(AuditChangeDisplay::Summary("Changed".to_owned()))
            );
            assert_eq!(
                diff(
                    "type",
                    "expression.update",
                    serde_json::json!(0),
                    serde_json::json!(1)
                ),
                None
            );
            assert_eq!(
                diff(
                    "position",
                    "role.update",
                    serde_json::json!(1),
                    serde_json::json!(2)
                ),
                None
            );
        });
    }

    #[test]
    fn permission_bits_become_added_and_removed_names() {
        let (added, removed) = permission_changes(
            Some(&serde_json::json!((1u64 << 9).to_string())),
            Some(&serde_json::json!(((1u64 << 10) | (1u64 << 7)).to_string())),
        );
        assert_eq!(
            added,
            vec!["View Audit Log".to_owned(), "Ban Members".to_owned()]
        );
        assert_eq!(removed, vec!["Kick Members".to_owned()]);
    }

    #[test]
    fn unknown_keys_are_humanized() {
        assert_eq!(change_key_label("someNewField"), "Some New Field");
        assert_eq!(change_key_label("name"), "Name");
    }

    #[test]
    fn filters_build_query_params() {
        let filters = SpaceAuditLogFilters {
            user_id: Some("1".to_owned()),
            action: Some("member.kick".to_owned()),
        };
        assert_eq!(
            filters.params(Some("99")),
            vec![
                ("before", "99".to_owned()),
                ("userId", "1".to_owned()),
                ("action", "member.kick".to_owned()),
            ]
        );
    }
}
