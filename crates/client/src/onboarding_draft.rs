use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use mutualzz_protocol::{Channel, ChannelType, Role, Space};
use serde::Serialize;

use crate::permissions::{
    OverwriteTarget, PERMISSION_ADMINISTRATOR, PERMISSION_BAN_MEMBERS, PERMISSION_KICK_MEMBERS,
    PERMISSION_MANAGE_CHANNELS, PERMISSION_MANAGE_EXPRESSIONS, PERMISSION_MANAGE_MESSAGES,
    PERMISSION_MANAGE_NICKNAMES, PERMISSION_MANAGE_ROLES, PERMISSION_MANAGE_SPACE,
    PERMISSION_MANAGE_THREADS, PERMISSION_MODERATE_MEMBERS, PERMISSION_SEND_MESSAGES,
    PERMISSION_VIEW_CHANNEL, has_permission, resolve_base_bits, resolve_effective_channel_bits,
};
use crate::space_onboarding::{
    ONBOARDING_PROMPT_TYPE_DROPDOWN, ONBOARDING_PROMPT_TYPE_MULTIPLE_CHOICE, OnboardingOption,
    OnboardingPrompt, SpaceOnboarding,
};
use crate::state::ClientState;

pub const ONBOARDING_MODE_DEFAULT: u8 = 0;
pub const ONBOARDING_MODE_ADVANCED: u8 = 1;
pub const ONBOARDING_MIN_DEFAULT_CHANNELS: usize = 3;
pub const ONBOARDING_MIN_SENDABLE_CHANNELS: usize = 2;
pub const ONBOARDING_MAX_DEFAULT_CHANNELS: usize = 50;
pub const ONBOARDING_MAX_PROMPTS: usize = 15;
pub const ONBOARDING_MAX_OPTIONS: usize = 25;
pub const ONBOARDING_MAX_OPTION_ROLES: usize = 10;
pub const ONBOARDING_MAX_OPTION_CHANNELS: usize = 25;
pub const ONBOARDING_PROMPT_TITLE_MAX: usize = 100;
pub const ONBOARDING_OPTION_TITLE_MAX: usize = 50;
pub const ONBOARDING_OPTION_DESCRIPTION_MAX: usize = 100;
const DROPDOWN_AFTER_OPTIONS: usize = 12;
const PERMISSION_MANAGE_WEBHOOKS: u64 = 1 << 4;
const PERMISSION_MANAGE_EVENTS: u64 = 1 << 48;

pub const ONBOARDING_FORBIDDEN_BITS: u64 = PERMISSION_ADMINISTRATOR
    | PERMISSION_MANAGE_SPACE
    | PERMISSION_MANAGE_CHANNELS
    | PERMISSION_MANAGE_ROLES
    | PERMISSION_MANAGE_WEBHOOKS
    | PERMISSION_MANAGE_EXPRESSIONS
    | PERMISSION_MANAGE_NICKNAMES
    | PERMISSION_MANAGE_MESSAGES
    | PERMISSION_MANAGE_THREADS
    | PERMISSION_MANAGE_EVENTS
    | PERMISSION_KICK_MEMBERS
    | PERMISSION_BAN_MEMBERS
    | PERMISSION_MODERATE_MEMBERS;

static DRAFT_KEY_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn new_draft_key() -> String {
    format!(
        "draft-{}",
        DRAFT_KEY_COUNTER.fetch_add(1, Ordering::Relaxed) + 1
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingOptionDraft {
    pub key: String,
    pub id: Option<String>,
    pub title: String,
    pub description: String,
    pub emoji_unicode: Option<String>,
    pub emoji_id: Option<String>,
    pub role_ids: Vec<String>,
    pub channel_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingPromptDraft {
    pub key: String,
    pub id: Option<String>,
    pub title: String,
    pub single_select: bool,
    pub required: bool,
    pub in_onboarding: bool,
    pub options: Vec<OnboardingOptionDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnboardingDraft {
    pub enabled: bool,
    pub mode: u8,
    pub default_channel_ids: Vec<String>,
    pub prompts: Vec<OnboardingPromptDraft>,
}

pub fn empty_option() -> OnboardingOptionDraft {
    OnboardingOptionDraft {
        key: new_draft_key(),
        id: None,
        title: String::new(),
        description: String::new(),
        emoji_unicode: None,
        emoji_id: None,
        role_ids: Vec::new(),
        channel_ids: Vec::new(),
    }
}

pub fn empty_prompt(in_onboarding: bool) -> OnboardingPromptDraft {
    OnboardingPromptDraft {
        key: new_draft_key(),
        id: None,
        title: String::new(),
        single_select: false,
        required: false,
        in_onboarding,
        options: Vec::new(),
    }
}

fn prompt_type(prompt: &OnboardingPromptDraft) -> u8 {
    if prompt.options.len() > DROPDOWN_AFTER_OPTIONS {
        ONBOARDING_PROMPT_TYPE_DROPDOWN
    } else {
        ONBOARDING_PROMPT_TYPE_MULTIPLE_CHOICE
    }
}

pub fn to_onboarding_draft(onboarding: Option<&SpaceOnboarding>) -> OnboardingDraft {
    let Some(onboarding) = onboarding else {
        return OnboardingDraft::default();
    };
    OnboardingDraft {
        enabled: onboarding.enabled,
        mode: onboarding.mode,
        default_channel_ids: onboarding.default_channel_ids.clone(),
        prompts: onboarding
            .prompts
            .iter()
            .map(|prompt| OnboardingPromptDraft {
                key: prompt.id.clone(),
                id: Some(prompt.id.clone()),
                title: prompt.title.clone(),
                single_select: prompt.single_select,
                required: prompt.required,
                in_onboarding: prompt.in_onboarding,
                options: prompt
                    .options
                    .iter()
                    .map(|option| OnboardingOptionDraft {
                        key: option.id.clone(),
                        id: Some(option.id.clone()),
                        title: option.title.clone(),
                        description: option.description.clone().unwrap_or_default(),
                        emoji_unicode: option.emoji_unicode.clone(),
                        emoji_id: option.emoji_id.clone(),
                        role_ids: option.role_ids.clone(),
                        channel_ids: option.channel_ids.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingOptionBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub emoji_unicode: Option<String>,
    pub emoji_id: Option<String>,
    pub role_ids: Vec<String>,
    pub channel_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingPromptBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub prompt_type: u8,
    pub title: String,
    pub single_select: bool,
    pub required: bool,
    pub in_onboarding: bool,
    pub options: Vec<OnboardingOptionBody>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingBody {
    pub enabled: bool,
    pub mode: u8,
    pub default_channel_ids: Vec<String>,
    pub prompts: Vec<OnboardingPromptBody>,
}

fn trimmed_or_none(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub fn to_onboarding_body(draft: &OnboardingDraft) -> OnboardingBody {
    OnboardingBody {
        enabled: draft.enabled,
        mode: draft.mode,
        default_channel_ids: draft.default_channel_ids.clone(),
        prompts: draft
            .prompts
            .iter()
            .map(|prompt| OnboardingPromptBody {
                id: prompt.id.clone(),
                prompt_type: prompt_type(prompt),
                title: prompt.title.trim().to_owned(),
                single_select: prompt.single_select,
                required: prompt.in_onboarding && prompt.required,
                in_onboarding: prompt.in_onboarding,
                options: prompt
                    .options
                    .iter()
                    .map(|option| OnboardingOptionBody {
                        id: option.id.clone(),
                        title: option.title.trim().to_owned(),
                        description: trimmed_or_none(&option.description),
                        emoji_unicode: option.emoji_unicode.clone(),
                        emoji_id: option.emoji_id.clone(),
                        role_ids: option.role_ids.clone(),
                        channel_ids: option.channel_ids.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub fn same_draft(first: &OnboardingDraft, second: &OnboardingDraft) -> bool {
    to_onboarding_body(first) == to_onboarding_body(second)
}

pub fn is_option_complete(option: &OnboardingOptionDraft) -> bool {
    !option.title.trim().is_empty()
        && (!option.role_ids.is_empty() || !option.channel_ids.is_empty())
}

pub fn is_prompt_complete(prompt: &OnboardingPromptDraft) -> bool {
    !prompt.title.trim().is_empty()
        && !prompt.options.is_empty()
        && prompt.options.iter().all(is_option_complete)
}

pub fn to_preview_onboarding(space_id: &str, draft: &OnboardingDraft) -> SpaceOnboarding {
    SpaceOnboarding {
        space_id: space_id.to_owned(),
        enabled: true,
        mode: draft.mode,
        default_channel_ids: draft.default_channel_ids.clone(),
        responses: Vec::new(),
        prompts: draft
            .prompts
            .iter()
            .map(|prompt| OnboardingPrompt {
                id: prompt.key.clone(),
                prompt_type: prompt_type(prompt),
                title: prompt.title.clone(),
                single_select: prompt.single_select,
                required: prompt.required,
                in_onboarding: prompt.in_onboarding,
                options: prompt
                    .options
                    .iter()
                    .map(|option| OnboardingOption {
                        id: option.key.clone(),
                        title: option.title.clone(),
                        description: trimmed_or_none(&option.description),
                        emoji_unicode: option.emoji_unicode.clone(),
                        emoji_id: option.emoji_id.clone(),
                        role_ids: option.role_ids.clone(),
                        channel_ids: option.channel_ids.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub fn is_onboarding_channel(channel: &Channel) -> bool {
    channel.channel_type != ChannelType::Category && !channel.is_thread()
}

pub fn space_channels<'state>(state: &'state ClientState, space_id: &str) -> Vec<&'state Channel> {
    state
        .channels
        .values()
        .filter(|channel| channel.space_id.as_deref() == Some(space_id))
        .collect()
}

pub fn everyone_channel_bits(state: &ClientState, space: &Space, channel: &Channel) -> u64 {
    let roles = space.roles.as_deref().unwrap_or_default();
    let everyone_ids = [space.id.clone()];
    let base_bits = resolve_base_bits(&space.id, roles, &everyone_ids);
    let parent_overwrites = channel
        .parent_id
        .as_deref()
        .and_then(|parent_id| state.channels.get(parent_id))
        .and_then(|parent| parent.overwrites.as_deref())
        .unwrap_or_default();
    resolve_effective_channel_bits(
        base_bits,
        &OverwriteTarget {
            everyone_role_id: &space.id,
            member_role_ids: &everyone_ids,
            user_id: "0",
        },
        parent_overwrites,
        channel.overwrites.as_deref().unwrap_or_default(),
    )
}

pub fn everyone_can_view(state: &ClientState, space: &Space, channel: &Channel) -> bool {
    has_permission(
        everyone_channel_bits(state, space, channel),
        PERMISSION_VIEW_CHANNEL,
    )
}

pub fn everyone_can_send(state: &ClientState, space: &Space, channel: &Channel) -> bool {
    has_permission(
        everyone_channel_bits(state, space, channel),
        PERMISSION_VIEW_CHANNEL | PERMISSION_SEND_MESSAGES,
    )
}

pub fn category_children(
    state: &ClientState,
    space_id: &str,
    channel_id: &str,
) -> Option<Vec<String>> {
    let category = state
        .channels
        .get(channel_id)
        .filter(|channel| channel.channel_type == ChannelType::Category)?;
    if category.space_id.as_deref() != Some(space_id) {
        return None;
    }
    Some(
        space_channels(state, space_id)
            .into_iter()
            .filter(|channel| {
                channel.parent_id.as_deref() == Some(category.id.as_str())
                    && is_onboarding_channel(channel)
            })
            .map(|channel| channel.id.clone())
            .collect(),
    )
}

fn reachable_channel_ids(
    state: &ClientState,
    space_id: &str,
    channel_ids: &[String],
) -> Vec<String> {
    channel_ids
        .iter()
        .flat_map(|channel_id| {
            category_children(state, space_id, channel_id)
                .unwrap_or_else(|| vec![channel_id.clone()])
        })
        .collect()
}

pub fn onboarding_channel_ids(
    state: &ClientState,
    space_id: &str,
    draft: &OnboardingDraft,
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut channel_ids = Vec::new();
    let mut push = |channel_id: String| {
        if seen.insert(channel_id.clone()) {
            channel_ids.push(channel_id);
        }
    };
    for channel_id in &draft.default_channel_ids {
        push(channel_id.clone());
    }
    if draft.mode == ONBOARDING_MODE_ADVANCED {
        for prompt in &draft.prompts {
            for option in &prompt.options {
                for channel_id in reachable_channel_ids(state, space_id, &option.channel_ids) {
                    push(channel_id);
                }
            }
        }
    }
    channel_ids
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RequirementCounts {
    pub visible: usize,
    pub sendable: usize,
}

impl RequirementCounts {
    pub fn visible_met(&self) -> bool {
        self.visible >= ONBOARDING_MIN_DEFAULT_CHANNELS
    }

    pub fn sendable_met(&self) -> bool {
        self.sendable >= ONBOARDING_MIN_SENDABLE_CHANNELS
    }

    pub fn channels_ready(&self) -> bool {
        self.visible_met() && self.sendable_met()
    }
}

pub fn requirement_counts(
    state: &ClientState,
    space_id: &str,
    draft: &OnboardingDraft,
) -> RequirementCounts {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return RequirementCounts::default();
    };
    let channels: Vec<&Channel> = onboarding_channel_ids(state, space_id, draft)
        .iter()
        .filter_map(|channel_id| state.channels.get(channel_id.as_str()))
        .collect();
    RequirementCounts {
        visible: channels
            .iter()
            .filter(|channel| everyone_can_view(state, space, channel))
            .count(),
        sendable: channels
            .iter()
            .filter(|channel| everyone_can_send(state, space, channel))
            .count(),
    }
}

#[derive(Debug, Clone)]
pub struct OnboardingChannelGroup {
    pub category: Option<Channel>,
    pub channels: Vec<Channel>,
}

pub fn group_onboarding_channels(
    state: &ClientState,
    space_id: &str,
) -> Vec<OnboardingChannelGroup> {
    let channels = space_channels(state, space_id);
    let by_position = |first: &&Channel, second: &&Channel| first.position.cmp(&second.position);
    let listed: Vec<&Channel> = channels
        .iter()
        .copied()
        .filter(|channel| is_onboarding_channel(channel))
        .collect();
    let mut groups = Vec::new();
    let mut uncategorized: Vec<&Channel> = listed
        .iter()
        .copied()
        .filter(|channel| channel.parent_id.is_none())
        .collect();
    uncategorized.sort_by(by_position);
    if !uncategorized.is_empty() {
        groups.push(OnboardingChannelGroup {
            category: None,
            channels: uncategorized.into_iter().cloned().collect(),
        });
    }
    let mut categories: Vec<&Channel> = channels
        .iter()
        .copied()
        .filter(|channel| channel.channel_type == ChannelType::Category)
        .collect();
    categories.sort_by(by_position);
    for category in categories {
        let mut children: Vec<&Channel> = listed
            .iter()
            .copied()
            .filter(|channel| channel.parent_id.as_deref() == Some(category.id.as_str()))
            .collect();
        children.sort_by(by_position);
        if !children.is_empty() {
            groups.push(OnboardingChannelGroup {
                category: Some(category.clone()),
                channels: children.into_iter().cloned().collect(),
            });
        }
    }
    groups
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelCoverage {
    pub covered: usize,
    pub total: usize,
}

impl ChannelCoverage {
    pub fn missing(&self) -> usize {
        self.total - self.covered
    }
}

pub fn channel_coverage(
    state: &ClientState,
    space_id: &str,
    draft: &OnboardingDraft,
) -> ChannelCoverage {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return ChannelCoverage {
            covered: 0,
            total: 0,
        };
    };
    let public: Vec<Channel> = group_onboarding_channels(state, space_id)
        .into_iter()
        .flat_map(|group| group.channels)
        .filter(|channel| everyone_can_view(state, space, channel))
        .collect();
    let mut covered_ids: HashSet<String> = draft.default_channel_ids.iter().cloned().collect();
    for prompt in &draft.prompts {
        for option in &prompt.options {
            covered_ids.extend(reachable_channel_ids(state, space_id, &option.channel_ids));
        }
    }
    let covered = public
        .iter()
        .filter(|channel| covered_ids.contains(&channel.id))
        .count();
    ChannelCoverage {
        covered,
        total: public.len(),
    }
}

pub fn is_role_safe_for_onboarding(role: &Role) -> bool {
    role.allow & ONBOARDING_FORBIDDEN_BITS == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleBlock {
    Unsafe,
    AboveYou,
}

pub fn onboarding_role_block(state: &ClientState, space: &Space, role: &Role) -> Option<RoleBlock> {
    if !is_role_safe_for_onboarding(role) {
        return Some(RoleBlock::Unsafe);
    }
    let user_id = state.current_user.as_ref()?.id.as_str();
    let member_role_ids = state
        .own_space_member(&space.id)
        .map(|member| member.role_ids())
        .unwrap_or_default();
    let base = crate::permissions::member_base_permissions(space, user_id, &member_role_ids);
    let bypasses = space.owner_id.as_deref() == Some(user_id)
        || has_permission(base, PERMISSION_ADMINISTRATOR);
    if bypasses {
        return None;
    }
    let highest_position =
        crate::roles::highest_role(space, member_role_ids.iter().map(String::as_str))
            .map_or(-1, |role| role.position);
    (role.position >= highest_position).then_some(RoleBlock::AboveYou)
}

pub fn toggle_id(ids: &[String], id: &str) -> Vec<String> {
    if ids.iter().any(|current| current == id) {
        ids.iter()
            .filter(|current| current.as_str() != id)
            .cloned()
            .collect()
    } else {
        ids.iter()
            .cloned()
            .chain(std::iter::once(id.to_owned()))
            .collect()
    }
}

pub fn toggle_group(selected: &[String], eligible_ids: &[String]) -> Vec<String> {
    let all_picked =
        !eligible_ids.is_empty() && eligible_ids.iter().all(|id| selected.contains(id));
    if all_picked {
        selected
            .iter()
            .filter(|id| !eligible_ids.contains(id))
            .cloned()
            .collect()
    } else {
        let mut next = selected.to_vec();
        for id in eligible_ids {
            if !next.contains(id) {
                next.push(id.clone());
            }
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(title: &str, role_ids: &[&str]) -> OnboardingOptionDraft {
        OnboardingOptionDraft {
            title: title.to_owned(),
            role_ids: role_ids.iter().map(|id| (*id).to_owned()).collect(),
            ..empty_option()
        }
    }

    #[test]
    fn prompts_are_complete_with_a_title_and_finished_answers() {
        let mut prompt = empty_prompt(true);
        assert!(!is_prompt_complete(&prompt));
        prompt.title = "Games".into();
        assert!(!is_prompt_complete(&prompt));
        prompt.options.push(option("Minecraft", &[]));
        assert!(!is_prompt_complete(&prompt));
        prompt.options[0].role_ids.push("1".into());
        assert!(is_prompt_complete(&prompt));
    }

    #[test]
    fn body_turns_many_answers_into_a_dropdown_and_drops_post_join_required() {
        let mut prompt = empty_prompt(false);
        prompt.required = true;
        prompt.title = "  Topics ".into();
        prompt.options = (0..13)
            .map(|index| option(&format!("Topic {index}"), &["1"]))
            .collect();
        let body = to_onboarding_body(&OnboardingDraft {
            prompts: vec![prompt],
            ..OnboardingDraft::default()
        });
        assert_eq!(body.prompts[0].prompt_type, ONBOARDING_PROMPT_TYPE_DROPDOWN);
        assert!(!body.prompts[0].required);
        assert_eq!(body.prompts[0].title, "Topics");
        let json = serde_json::to_value(&body.prompts[0]).expect("serializes");
        assert!(json.get("id").is_none());
        assert_eq!(json["type"], 1);
    }

    #[test]
    fn group_toggle_adds_missing_or_removes_all() {
        let ids = |values: &[&str]| {
            values
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            toggle_group(&ids(&["a"]), &ids(&["a", "b"])),
            ids(&["a", "b"])
        );
        assert_eq!(
            toggle_group(&ids(&["a", "b", "c"]), &ids(&["a", "b"])),
            ids(&["c"])
        );
        assert_eq!(toggle_id(&ids(&["a"]), "a"), ids(&[]));
    }
}
