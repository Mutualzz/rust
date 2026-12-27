use std::collections::HashSet;

use mutualzz_protocol::{
    AutoModAlert, MESSAGE_TYPE_AUTOMOD_ALERT, MESSAGE_TYPE_SYSTEM, Message, MessageEmbed,
};
use serde::{Deserialize, Serialize};

use crate::query::QueryKey;

pub const AUTOMOD_STALE_SECS: u64 = 60;

pub const TRIGGER_KEYWORD: u8 = 1;
pub const TRIGGER_SPAM: u8 = 3;
pub const TRIGGER_KEYWORD_PRESET: u8 = 4;
pub const TRIGGER_MENTION_SPAM: u8 = 5;
pub const TRIGGER_MEMBER_PROFILE: u8 = 6;

pub const PRESET_PROFANITY: u8 = 1;
pub const PRESET_SEXUAL_CONTENT: u8 = 2;
pub const PRESET_SLURS: u8 = 3;
pub const PRESETS: [u8; 3] = [PRESET_PROFANITY, PRESET_SEXUAL_CONTENT, PRESET_SLURS];

pub const ACTION_BLOCK_MESSAGE: u8 = 1;
pub const ACTION_SEND_ALERT_MESSAGE: u8 = 2;
pub const ACTION_TIMEOUT: u8 = 3;

pub const AUTOMOD_RULE_NAME_MAX_LENGTH: usize = 100;
pub const AUTOMOD_KEYWORD_MAX_COUNT: usize = 1000;
pub const AUTOMOD_KEYWORD_MAX_LENGTH: usize = 60;
pub const AUTOMOD_REGEX_MAX_COUNT: usize = 10;
pub const AUTOMOD_REGEX_MAX_LENGTH: usize = 260;
pub const AUTOMOD_ALLOW_LIST_MAX_COUNT: usize = 100;
pub const AUTOMOD_PRESET_ALLOW_LIST_MAX_COUNT: usize = 1000;
pub const AUTOMOD_MENTION_LIMIT_MAX: u32 = 50;
pub const AUTOMOD_EXEMPT_ROLES_MAX: usize = 20;
pub const AUTOMOD_EXEMPT_CHANNELS_MAX: usize = 50;
pub const AUTOMOD_CUSTOM_MESSAGE_MAX_LENGTH: usize = 150;

pub const DEFAULT_MENTION_LIMIT: u32 = 20;
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 60;

pub const SINGLE_RULE_TYPES: [u8; 4] = [
    TRIGGER_KEYWORD_PRESET,
    TRIGGER_MENTION_SPAM,
    TRIGGER_SPAM,
    TRIGGER_MEMBER_PROFILE,
];

pub const SPAM_CHECK_KEYS: [&str; 4] = [
    "repeatedMessages",
    "linkFloods",
    "mentionRaids",
    "fastFlooding",
];

pub struct SpamThreshold {
    pub count: u32,
    pub window_seconds: u32,
}

pub const LINK_FLOOD_PER_MESSAGE: u32 = 6;

pub fn spam_threshold(check: &str) -> SpamThreshold {
    match check {
        "repeatedMessages" => SpamThreshold {
            count: 4,
            window_seconds: 60,
        },
        "linkFloods" => SpamThreshold {
            count: 12,
            window_seconds: 60,
        },
        "mentionRaids" => SpamThreshold {
            count: 20,
            window_seconds: 60,
        },
        _ => SpamThreshold {
            count: 10,
            window_seconds: 10,
        },
    }
}

pub const AUTOMOD_TIMEOUT_OPTIONS: [(&str, u64); 6] = [
    ("seconds60", 60),
    ("minutes5", 300),
    ("minutes10", 600),
    ("hour1", 3600),
    ("day1", 86400),
    ("week1", 604800),
];

pub fn rule_limit(trigger_type: u8) -> usize {
    if trigger_type == TRIGGER_KEYWORD {
        6
    } else {
        1
    }
}

pub fn allowed_actions(trigger_type: u8) -> &'static [u8] {
    match trigger_type {
        TRIGGER_KEYWORD | TRIGGER_MENTION_SPAM => &[
            ACTION_BLOCK_MESSAGE,
            ACTION_SEND_ALERT_MESSAGE,
            ACTION_TIMEOUT,
        ],
        _ => &[ACTION_BLOCK_MESSAGE, ACTION_SEND_ALERT_MESSAGE],
    }
}

pub fn trigger_type_key(trigger_type: u8) -> &'static str {
    match trigger_type {
        TRIGGER_KEYWORD => "keyword",
        TRIGGER_KEYWORD_PRESET => "preset",
        TRIGGER_MENTION_SPAM => "mentionSpam",
        TRIGGER_SPAM => "spam",
        _ => "profile",
    }
}

pub fn preset_key(preset: u8) -> &'static str {
    match preset {
        PRESET_PROFANITY => "profanity",
        PRESET_SEXUAL_CONTENT => "sexualContent",
        _ => "slurs",
    }
}

pub fn action_summary_key(action_type: u8) -> &'static str {
    match action_type {
        ACTION_BLOCK_MESSAGE => "space:automod.actionSummary.block",
        ACTION_SEND_ALERT_MESSAGE => "space:automod.actionSummary.alert",
        _ => "space:automod.actionSummary.timeout",
    }
}

pub fn automod_rules_query_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "automod-rules"])
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpamChecks {
    #[serde(default)]
    pub repeated_messages: bool,
    #[serde(default)]
    pub link_floods: bool,
    #[serde(default)]
    pub mention_raids: bool,
    #[serde(default)]
    pub fast_flooding: bool,
}

impl SpamChecks {
    pub fn all_on() -> Self {
        Self {
            repeated_messages: true,
            link_floods: true,
            mention_raids: true,
            fast_flooding: true,
        }
    }

    pub fn get(&self, check: &str) -> bool {
        match check {
            "repeatedMessages" => self.repeated_messages,
            "linkFloods" => self.link_floods,
            "mentionRaids" => self.mention_raids,
            _ => self.fast_flooding,
        }
    }

    pub fn set(&mut self, check: &str, value: bool) {
        match check {
            "repeatedMessages" => self.repeated_messages = value,
            "linkFloods" => self.link_floods = value,
            "mentionRaids" => self.mention_raids = value,
            _ => self.fast_flooding = value,
        }
    }

    fn any(&self) -> bool {
        self.repeated_messages || self.link_floods || self.mention_raids || self.fast_flooding
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keyword_filter: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regex_patterns: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presets: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_list: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention_total_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spam: Option<SpamChecks>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u64>,
    #[serde(default)]
    pub custom_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoModAction {
    #[serde(rename = "type")]
    pub action_type: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ActionMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoModRule {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub trigger_type: u8,
    #[serde(default)]
    pub trigger_metadata: TriggerMetadata,
    #[serde(default)]
    pub actions: Vec<AutoModAction>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub exempt_role_ids: Vec<String>,
    #[serde(default)]
    pub exempt_channel_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoModRuleBody {
    pub name: String,
    pub trigger_metadata: TriggerMetadata,
    pub actions: Vec<AutoModAction>,
    pub exempt_role_ids: Vec<String>,
    pub exempt_channel_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoModRuleDraft {
    pub name: String,
    pub keywords_text: String,
    pub regex_text: String,
    pub allow_text: String,
    pub presets: Vec<u8>,
    pub mention_limit: u32,
    pub spam: SpamChecks,
    pub block: bool,
    pub custom_message: String,
    pub alert: bool,
    pub alert_channel_id: Option<String>,
    pub timeout: bool,
    pub timeout_seconds: u64,
    pub exempt_role_ids: Vec<String>,
    pub exempt_channel_ids: Vec<String>,
}

fn unique(entries: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    entries
        .filter(|entry| !entry.is_empty() && seen.insert(entry.clone()))
        .collect()
}

pub fn split_keywords(text: &str) -> Vec<String> {
    unique(text.split([',', '\n']).map(|entry| entry.trim().to_owned()))
}

pub fn split_lines(text: &str) -> Vec<String> {
    unique(text.split('\n').map(|entry| entry.trim().to_owned()))
}

fn action_of(rule: Option<&AutoModRule>, action_type: u8) -> Option<&AutoModAction> {
    rule?
        .actions
        .iter()
        .find(|action| action.action_type == action_type)
}

pub fn draft_from_rule(rule: Option<&AutoModRule>, default_name: String) -> AutoModRuleDraft {
    let metadata = rule
        .map(|rule| rule.trigger_metadata.clone())
        .unwrap_or_default();
    let block = action_of(rule, ACTION_BLOCK_MESSAGE);
    let alert = action_of(rule, ACTION_SEND_ALERT_MESSAGE);
    let timeout = action_of(rule, ACTION_TIMEOUT);
    AutoModRuleDraft {
        name: rule.map_or(default_name, |rule| rule.name.clone()),
        keywords_text: metadata.keyword_filter.unwrap_or_default().join(", "),
        regex_text: metadata.regex_patterns.unwrap_or_default().join("\n"),
        allow_text: metadata.allow_list.unwrap_or_default().join(", "),
        presets: metadata.presets.unwrap_or_default(),
        mention_limit: metadata
            .mention_total_limit
            .unwrap_or(DEFAULT_MENTION_LIMIT),
        spam: metadata.spam.unwrap_or_else(SpamChecks::all_on),
        block: rule.is_none() || block.is_some(),
        custom_message: block
            .and_then(|action| action.metadata.as_ref())
            .and_then(|metadata| metadata.custom_message.clone())
            .unwrap_or_default(),
        alert: alert.is_some(),
        alert_channel_id: alert
            .and_then(|action| action.metadata.as_ref())
            .and_then(|metadata| metadata.channel_id.clone()),
        timeout: timeout.is_some(),
        timeout_seconds: timeout
            .and_then(|action| action.metadata.as_ref())
            .and_then(|metadata| metadata.duration_seconds)
            .unwrap_or(DEFAULT_TIMEOUT_SECONDS),
        exempt_role_ids: rule
            .map(|rule| rule.exempt_role_ids.clone())
            .unwrap_or_default(),
        exempt_channel_ids: rule
            .map(|rule| rule.exempt_channel_ids.clone())
            .unwrap_or_default(),
    }
}

fn uses_keywords(trigger_type: u8) -> bool {
    trigger_type == TRIGGER_KEYWORD || trigger_type == TRIGGER_MEMBER_PROFILE
}

pub fn draft_metadata(trigger_type: u8, draft: &AutoModRuleDraft) -> TriggerMetadata {
    if uses_keywords(trigger_type) {
        return TriggerMetadata {
            keyword_filter: Some(split_keywords(&draft.keywords_text)),
            regex_patterns: Some(split_lines(&draft.regex_text)),
            allow_list: Some(split_keywords(&draft.allow_text)),
            ..TriggerMetadata::default()
        };
    }
    if trigger_type == TRIGGER_KEYWORD_PRESET {
        return TriggerMetadata {
            presets: Some(draft.presets.clone()),
            allow_list: Some(split_keywords(&draft.allow_text)),
            ..TriggerMetadata::default()
        };
    }
    if trigger_type == TRIGGER_MENTION_SPAM {
        return TriggerMetadata {
            mention_total_limit: Some(draft.mention_limit),
            ..TriggerMetadata::default()
        };
    }
    TriggerMetadata {
        spam: Some(draft.spam.clone()),
        ..TriggerMetadata::default()
    }
}

pub fn draft_actions(trigger_type: u8, draft: &AutoModRuleDraft) -> Vec<AutoModAction> {
    let mut actions = Vec::new();
    if draft.block {
        let custom_message = draft.custom_message.trim();
        actions.push(AutoModAction {
            action_type: ACTION_BLOCK_MESSAGE,
            metadata: Some(ActionMetadata {
                custom_message: (!custom_message.is_empty()).then(|| custom_message.to_owned()),
                ..ActionMetadata::default()
            }),
        });
    }
    if draft.alert
        && let Some(channel_id) = draft.alert_channel_id.clone()
    {
        actions.push(AutoModAction {
            action_type: ACTION_SEND_ALERT_MESSAGE,
            metadata: Some(ActionMetadata {
                channel_id: Some(channel_id),
                ..ActionMetadata::default()
            }),
        });
    }
    if draft.timeout && allowed_actions(trigger_type).contains(&ACTION_TIMEOUT) {
        actions.push(AutoModAction {
            action_type: ACTION_TIMEOUT,
            metadata: Some(ActionMetadata {
                duration_seconds: Some(draft.timeout_seconds),
                ..ActionMetadata::default()
            }),
        });
    }
    actions
}

pub fn draft_body(trigger_type: u8, draft: &AutoModRuleDraft) -> AutoModRuleBody {
    AutoModRuleBody {
        name: draft.name.trim().to_owned(),
        trigger_metadata: draft_metadata(trigger_type, draft),
        actions: draft_actions(trigger_type, draft),
        exempt_role_ids: draft.exempt_role_ids.clone(),
        exempt_channel_ids: draft.exempt_channel_ids.clone(),
    }
}

fn keyword_entry_valid(entry: &str) -> bool {
    let trimmed = entry.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= AUTOMOD_KEYWORD_MAX_LENGTH
        && !trimmed.replace('*', "").trim().is_empty()
}

fn metadata_valid(metadata: &TriggerMetadata) -> bool {
    let keywords_ok = metadata.keyword_filter.as_ref().is_none_or(|keywords| {
        keywords.len() <= AUTOMOD_KEYWORD_MAX_COUNT
            && keywords.iter().all(|entry| keyword_entry_valid(entry))
    });
    let regex_ok = metadata.regex_patterns.as_ref().is_none_or(|patterns| {
        patterns.len() <= AUTOMOD_REGEX_MAX_COUNT
            && patterns.iter().all(|pattern| {
                !pattern.is_empty() && pattern.chars().count() <= AUTOMOD_REGEX_MAX_LENGTH
            })
    });
    let allow_ok = metadata.allow_list.as_ref().is_none_or(|entries| {
        entries.len() <= AUTOMOD_PRESET_ALLOW_LIST_MAX_COUNT
            && entries.iter().all(|entry| keyword_entry_valid(entry))
    });
    let mention_ok = metadata
        .mention_total_limit
        .is_none_or(|limit| (1..=AUTOMOD_MENTION_LIMIT_MAX).contains(&limit));
    keywords_ok && regex_ok && allow_ok && mention_ok
}

fn has_rule_issues(
    trigger_type: u8,
    metadata: &TriggerMetadata,
    actions: &[AutoModAction],
) -> bool {
    let count = |list: &Option<Vec<String>>| list.as_ref().map_or(0, Vec::len);
    if uses_keywords(trigger_type) {
        if count(&metadata.keyword_filter) == 0 && count(&metadata.regex_patterns) == 0 {
            return true;
        }
        if count(&metadata.allow_list) > AUTOMOD_ALLOW_LIST_MAX_COUNT {
            return true;
        }
    }
    if trigger_type == TRIGGER_KEYWORD_PRESET && metadata.presets.as_ref().is_none_or(Vec::is_empty)
    {
        return true;
    }
    if trigger_type == TRIGGER_MENTION_SPAM && metadata.mention_total_limit.is_none() {
        return true;
    }
    if trigger_type == TRIGGER_SPAM && !metadata.spam.as_ref().is_some_and(SpamChecks::any) {
        return true;
    }
    let allowed = allowed_actions(trigger_type);
    let mut seen = HashSet::new();
    actions.iter().any(|action| {
        let metadata = action.metadata.as_ref();
        !allowed.contains(&action.action_type)
            || !seen.insert(action.action_type)
            || (action.action_type == ACTION_SEND_ALERT_MESSAGE
                && metadata
                    .and_then(|metadata| metadata.channel_id.as_ref())
                    .is_none())
            || (action.action_type == ACTION_TIMEOUT
                && metadata
                    .and_then(|metadata| metadata.duration_seconds)
                    .is_none())
    })
}

pub fn is_draft_complete(trigger_type: u8, draft: &AutoModRuleDraft) -> bool {
    let body = draft_body(trigger_type, draft);
    let name_length = body.name.chars().count();
    let custom_message_ok =
        draft.custom_message.trim().chars().count() <= AUTOMOD_CUSTOM_MESSAGE_MAX_LENGTH;
    (1..=AUTOMOD_RULE_NAME_MAX_LENGTH).contains(&name_length)
        && (1..=3).contains(&body.actions.len())
        && body.exempt_role_ids.len() <= AUTOMOD_EXEMPT_ROLES_MAX
        && body.exempt_channel_ids.len() <= AUTOMOD_EXEMPT_CHANNELS_MAX
        && custom_message_ok
        && metadata_valid(&body.trigger_metadata)
        && !has_rule_issues(trigger_type, &body.trigger_metadata, &body.actions)
        && (!draft.alert || draft.alert_channel_id.is_some())
}

pub fn rule_action_types(rule: &AutoModRule) -> Vec<u8> {
    rule.actions
        .iter()
        .map(|action| action.action_type)
        .collect()
}

pub fn is_automod_block_error(error: &anyhow::Error) -> bool {
    crate::rest::rest_error(error).is_some_and(|rest_error| {
        rest_error
            .errors
            .iter()
            .any(|entry| entry.path == "automod")
    })
}

fn alert_of_embeds(embeds: Option<&Vec<MessageEmbed>>) -> Option<&AutoModAlert> {
    embeds?
        .iter()
        .find(|embed| embed.embed_type == "automod")
        .and_then(|embed| embed.automod.as_ref())
}

pub fn automod_alert_of(message: &Message) -> Option<&AutoModAlert> {
    alert_of_embeds(message.embeds.as_ref())
}

pub fn is_automod_alert_message(message: &Message) -> bool {
    message.message_type == MESSAGE_TYPE_AUTOMOD_ALERT
}

pub fn is_automod_notice(message: &Message) -> bool {
    message.message_type == MESSAGE_TYPE_SYSTEM && automod_alert_of(message).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(trigger_type: u8) -> AutoModRuleDraft {
        draft_from_rule(None, format!("rule-{trigger_type}"))
    }

    #[test]
    fn keywords_split_on_commas_and_lines_without_duplicates() {
        assert_eq!(
            split_keywords("cat, the mat\n*spoiler*, cat,  "),
            vec!["cat", "the mat", "*spoiler*"]
        );
        assert_eq!(split_lines("a\\s+\n\nb\na\\s+"), vec!["a\\s+", "b"]);
    }

    #[test]
    fn a_keyword_rule_needs_words_or_patterns() {
        let mut keyword = draft(TRIGGER_KEYWORD);
        assert!(!is_draft_complete(TRIGGER_KEYWORD, &keyword));
        keyword.keywords_text = "cat".to_owned();
        assert!(is_draft_complete(TRIGGER_KEYWORD, &keyword));
        keyword.keywords_text = "**".to_owned();
        assert!(!is_draft_complete(TRIGGER_KEYWORD, &keyword));
    }

    #[test]
    fn alerts_need_a_channel_and_spam_needs_a_check() {
        let mut spam = draft(TRIGGER_SPAM);
        assert!(is_draft_complete(TRIGGER_SPAM, &spam));
        spam.alert = true;
        assert!(!is_draft_complete(TRIGGER_SPAM, &spam));
        spam.alert_channel_id = Some("1".to_owned());
        assert!(is_draft_complete(TRIGGER_SPAM, &spam));
        spam.spam = SpamChecks::default();
        assert!(!is_draft_complete(TRIGGER_SPAM, &spam));
    }

    #[test]
    fn timeout_is_only_sent_for_rules_that_allow_it() {
        let mut preset = draft(TRIGGER_KEYWORD_PRESET);
        preset.timeout = true;
        assert!(
            draft_actions(TRIGGER_KEYWORD_PRESET, &preset)
                .iter()
                .all(|action| action.action_type != ACTION_TIMEOUT)
        );
        assert!(
            draft_actions(TRIGGER_MENTION_SPAM, &preset)
                .iter()
                .any(|action| action.action_type == ACTION_TIMEOUT)
        );
    }

    #[test]
    fn block_errors_are_read_from_the_automod_path() {
        let error = anyhow::Error::new(crate::rest::RestError {
            message: "Blocked".to_owned(),
            errors: vec![crate::rest::RestFieldError {
                path: "automod".to_owned(),
                message: "1".to_owned(),
            }],
            status: Some(400),
        });
        assert!(is_automod_block_error(&error));
        assert!(!is_automod_block_error(&anyhow::anyhow!("other")));
    }
}
