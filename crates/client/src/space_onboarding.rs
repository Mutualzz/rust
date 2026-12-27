use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::query::QueryKey;
use crate::state::ClientState;

pub const ONBOARDING_STALE_SECS: u64 = 60;
pub const ONBOARDING_PROMPT_TYPE_MULTIPLE_CHOICE: u8 = 0;
pub const ONBOARDING_PROMPT_TYPE_DROPDOWN: u8 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingOption {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub emoji_unicode: Option<String>,
    #[serde(default)]
    pub emoji_id: Option<String>,
    #[serde(default)]
    pub role_ids: Vec<String>,
    #[serde(default)]
    pub channel_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingPrompt {
    pub id: String,
    #[serde(rename = "type", default)]
    pub prompt_type: u8,
    pub title: String,
    #[serde(default)]
    pub single_select: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub in_onboarding: bool,
    #[serde(default)]
    pub options: Vec<OnboardingOption>,
}

impl OnboardingPrompt {
    pub fn is_dropdown(&self) -> bool {
        self.prompt_type == ONBOARDING_PROMPT_TYPE_DROPDOWN
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceOnboarding {
    #[serde(default)]
    pub space_id: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub mode: u8,
    #[serde(default)]
    pub default_channel_ids: Vec<String>,
    #[serde(default)]
    pub prompts: Vec<OnboardingPrompt>,
    #[serde(default)]
    pub responses: Vec<String>,
}

impl SpaceOnboarding {
    pub fn join_prompts(&self) -> Vec<&OnboardingPrompt> {
        self.prompts
            .iter()
            .filter(|prompt| prompt.in_onboarding)
            .collect()
    }
}

pub fn onboarding_query_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "onboarding"])
}

pub fn needs_onboarding(member_flags: u64) -> bool {
    member_flags & mutualzz_protocol::MEMBER_FLAG_ONBOARDING_STARTED != 0
        && member_flags & mutualzz_protocol::MEMBER_FLAG_ONBOARDING_COMPLETED == 0
}

pub fn toggle_answer(single_select: bool, selected: &[String], option_id: &str) -> Vec<String> {
    let already = selected.iter().any(|selected_id| selected_id == option_id);
    if single_select {
        return if already {
            Vec::new()
        } else {
            vec![option_id.to_owned()]
        };
    }
    if already {
        selected
            .iter()
            .filter(|selected_id| selected_id.as_str() != option_id)
            .cloned()
            .collect()
    } else {
        selected
            .iter()
            .cloned()
            .chain(std::iter::once(option_id.to_owned()))
            .collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct OnboardingSession {
    pub step_index: usize,
    answers: HashMap<String, Vec<String>>,
    answer_order: Vec<String>,
}

impl OnboardingSession {
    pub fn is_fresh(&self) -> bool {
        self.step_index == 0 && self.answers.is_empty()
    }

    pub fn answers_for(&self, prompt_id: &str) -> &[String] {
        self.answers
            .get(prompt_id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn set_answer(&mut self, prompt_id: &str, option_ids: Vec<String>) {
        if !self.answers.contains_key(prompt_id) {
            self.answer_order.push(prompt_id.to_owned());
        }
        self.answers.insert(prompt_id.to_owned(), option_ids);
    }

    pub fn selected_option_ids(&self) -> Vec<String> {
        self.answer_order
            .iter()
            .filter_map(|prompt_id| self.answers.get(prompt_id))
            .flatten()
            .cloned()
            .collect()
    }
}

pub fn onboarding_role_names(
    state: &ClientState,
    space_id: &str,
    prompt: &OnboardingPrompt,
    selected: &[String],
) -> Vec<String> {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return Vec::new();
    };
    let mut role_ids: Vec<&String> = Vec::new();
    for option in prompt
        .options
        .iter()
        .filter(|option| selected.contains(&option.id))
    {
        for role_id in &option.role_ids {
            if !role_ids.contains(&role_id) {
                role_ids.push(role_id);
            }
        }
    }
    role_ids
        .into_iter()
        .filter_map(|role_id| {
            space
                .roles
                .iter()
                .flatten()
                .find(|role| &role.id == role_id)
                .map(|role| format!("@{}", role.name))
        })
        .collect()
}

pub fn first_onboarding_channel(
    state: &ClientState,
    onboarding: &SpaceOnboarding,
) -> Option<String> {
    onboarding
        .default_channel_ids
        .iter()
        .find(|channel_id| {
            state
                .channels
                .get(channel_id.as_str())
                .is_some_and(|channel| {
                    channel.channel_type != mutualzz_protocol::ChannelType::Category
                        && !channel.is_thread()
                        && state.can_view_channel(&channel.id)
                })
        })
        .cloned()
}

pub fn is_customizable(onboarding: Option<&SpaceOnboarding>) -> bool {
    onboarding.is_some_and(|onboarding| onboarding.enabled && !onboarding.prompts.is_empty())
}

pub fn prompt_responses(onboarding: &SpaceOnboarding, prompt: &OnboardingPrompt) -> Vec<String> {
    prompt
        .options
        .iter()
        .filter(|option| onboarding.responses.contains(&option.id))
        .map(|option| option.id.clone())
        .collect()
}

pub fn changed_responses(
    onboarding: &SpaceOnboarding,
    prompt: &OnboardingPrompt,
    selected: &[String],
) -> Option<Vec<String>> {
    let answered_before = prompt
        .options
        .iter()
        .any(|option| onboarding.responses.contains(&option.id));
    if prompt.required && prompt.in_onboarding && answered_before && selected.is_empty() {
        return None;
    }
    let mut responses: Vec<String> = onboarding
        .responses
        .iter()
        .filter(|option_id| !prompt.options.iter().any(|option| &option.id == *option_id))
        .cloned()
        .collect();
    responses.extend(selected.iter().cloned());
    Some(responses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customize_onboarding() -> SpaceOnboarding {
        let option = |id: &str| OnboardingOption {
            id: id.to_owned(),
            ..OnboardingOption::default()
        };
        SpaceOnboarding {
            enabled: true,
            prompts: vec![
                OnboardingPrompt {
                    id: "required".into(),
                    required: true,
                    in_onboarding: true,
                    options: vec![option("a"), option("b")],
                    ..OnboardingPrompt::default()
                },
                OnboardingPrompt {
                    id: "later".into(),
                    required: true,
                    in_onboarding: false,
                    options: vec![option("c"), option("d")],
                    ..OnboardingPrompt::default()
                },
            ],
            responses: ids(&["d", "a"]),
            ..SpaceOnboarding::default()
        }
    }

    #[test]
    fn changing_one_question_keeps_the_other_answers() {
        let onboarding = customize_onboarding();
        let later = &onboarding.prompts[1];
        assert_eq!(prompt_responses(&onboarding, later), ids(&["d"]));
        assert_eq!(
            changed_responses(&onboarding, later, &ids(&["c"])),
            Some(ids(&["a", "c"]))
        );
    }

    #[test]
    fn an_answered_required_join_question_cannot_be_cleared() {
        let onboarding = customize_onboarding();
        assert_eq!(
            changed_responses(&onboarding, &onboarding.prompts[0], &[]),
            None
        );
        assert_eq!(
            changed_responses(&onboarding, &onboarding.prompts[1], &[]),
            Some(ids(&["a"]))
        );
    }

    #[test]
    fn customizing_needs_onboarding_with_questions() {
        let mut onboarding = customize_onboarding();
        assert!(is_customizable(Some(&onboarding)));
        onboarding.prompts.clear();
        assert!(!is_customizable(Some(&onboarding)));
        assert!(!is_customizable(None));
    }

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn only_started_and_unfinished_members_see_onboarding() {
        let started = mutualzz_protocol::MEMBER_FLAG_ONBOARDING_STARTED;
        let completed = mutualzz_protocol::MEMBER_FLAG_ONBOARDING_COMPLETED;
        assert!(needs_onboarding(started));
        assert!(!needs_onboarding(0));
        assert!(!needs_onboarding(started | completed));
    }

    #[test]
    fn single_select_replaces_and_clears_while_multi_select_toggles() {
        assert_eq!(toggle_answer(true, &ids(&["a"]), "b"), ids(&["b"]));
        assert!(toggle_answer(true, &ids(&["a"]), "a").is_empty());
        assert_eq!(toggle_answer(false, &ids(&["a"]), "b"), ids(&["a", "b"]));
        assert_eq!(toggle_answer(false, &ids(&["a", "b"]), "a"), ids(&["b"]));
    }

    #[test]
    fn selected_options_keep_the_order_questions_were_answered_in() {
        let mut session = OnboardingSession::default();
        assert!(session.is_fresh());
        session.set_answer("second", ids(&["x"]));
        session.set_answer("first", ids(&["y", "z"]));
        session.set_answer("second", ids(&["w"]));
        assert_eq!(session.selected_option_ids(), ids(&["w", "y", "z"]));
        assert!(!session.is_fresh());
    }

    #[test]
    fn onboarding_parses_the_server_shape() {
        let onboarding: SpaceOnboarding = serde_json::from_value(serde_json::json!({
            "spaceId": "1",
            "enabled": true,
            "mode": 0,
            "defaultChannelIds": ["2"],
            "prompts": [{
                "id": "3",
                "type": 1,
                "title": "Games?",
                "singleSelect": false,
                "required": true,
                "inOnboarding": true,
                "options": [{
                    "id": "4",
                    "title": "Minecraft",
                    "description": null,
                    "emojiUnicode": "⛏️",
                    "emojiId": null,
                    "roleIds": ["5"],
                    "channelIds": []
                }]
            }],
            "responses": ["4"]
        }))
        .expect("parses");
        assert!(onboarding.prompts[0].is_dropdown());
        assert_eq!(onboarding.join_prompts().len(), 1);
        assert_eq!(onboarding.responses, ids(&["4"]));
    }
}
