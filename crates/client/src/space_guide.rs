use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::query::QueryKey;
use crate::space_onboarding::SpaceOnboarding;

pub const SPACE_GUIDE_STALE_SECS: u64 = 60;
pub const SPACE_GUIDE_TODO_ACTION_VIEW: u8 = 0;
pub const SPACE_GUIDE_TODO_ACTION_CHAT: u8 = 1;
pub const SPACE_GUIDE_MAX_TODOS: usize = 5;
pub const SPACE_GUIDE_MAX_RESOURCES: usize = 7;
pub const SPACE_GUIDE_WELCOME_MAX_LENGTH: usize = 300;
pub const SPACE_GUIDE_TODO_TITLE_MAX_LENGTH: usize = 60;
pub const SPACE_GUIDE_RESOURCE_TITLE_MAX_LENGTH: usize = 60;
pub const SPACE_GUIDE_RESOURCE_DESCRIPTION_MAX_LENGTH: usize = 200;
pub const SPACE_GUIDE_WELCOME_MENTION: &str = "[@username]";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceGuideTodo {
    pub id: String,
    pub title: String,
    pub channel_id: String,
    pub action: u8,
    #[serde(default)]
    pub emoji_unicode: Option<String>,
    #[serde(default)]
    pub emoji_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceGuideResource {
    pub id: String,
    pub channel_id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceGuide {
    pub space_id: String,
    pub enabled: bool,
    #[serde(default)]
    pub welcome_author_id: Option<String>,
    #[serde(default)]
    pub welcome_message: String,
    #[serde(default)]
    pub todos: Vec<SpaceGuideTodo>,
    #[serde(default)]
    pub resources: Vec<SpaceGuideResource>,
    #[serde(default)]
    pub completed_todo_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideProgress {
    pub done: usize,
    pub total: usize,
}

impl GuideProgress {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.done as f32 / self.total as f32
        }
    }

    pub fn shows_get_started(&self) -> bool {
        self.total > 0 && self.done < self.total
    }
}

pub fn space_guide_query_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "guide"])
}

pub fn is_space_guide_active(
    onboarding: Option<&SpaceOnboarding>,
    guide: Option<&SpaceGuide>,
) -> bool {
    onboarding.is_some_and(|onboarding| onboarding.enabled)
        && guide.is_some_and(|guide| guide.enabled)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideRulesTodo {
    pub done: bool,
}

pub fn guide_rules_todo(screening_enabled: bool, member_flags: u64) -> Option<GuideRulesTodo> {
    screening_enabled.then(|| GuideRulesTodo {
        done: !crate::permissions::has_pending_rules(member_flags),
    })
}

pub fn space_guide_progress(
    guide: &SpaceGuide,
    rules_todo: Option<GuideRulesTodo>,
) -> GuideProgress {
    let completed: HashSet<&str> = guide
        .completed_todo_ids
        .iter()
        .map(String::as_str)
        .collect();
    let rules_done = usize::from(rules_todo.is_some_and(|todo| todo.done));
    GuideProgress {
        done: guide
            .todos
            .iter()
            .filter(|todo| completed.contains(todo.id.as_str()))
            .count()
            + rules_done,
        total: guide.todos.len() + usize::from(rules_todo.is_some()),
    }
}

pub fn is_todo_done(guide: &SpaceGuide, todo_id: &str) -> bool {
    guide.completed_todo_ids.iter().any(|id| id == todo_id)
}

pub fn mark_todos_done(guide: &mut SpaceGuide, todo_ids: &[String]) {
    for todo_id in todo_ids {
        if !guide.completed_todo_ids.contains(todo_id) {
            guide.completed_todo_ids.push(todo_id.clone());
        }
    }
}

pub fn pending_guide_todos(
    guide: Option<&SpaceGuide>,
    channel_id: &str,
    action: u8,
) -> Vec<String> {
    let Some(guide) = guide.filter(|guide| guide.enabled) else {
        return Vec::new();
    };
    guide
        .todos
        .iter()
        .filter(|todo| {
            todo.channel_id == channel_id && todo.action == action && !is_todo_done(guide, &todo.id)
        })
        .map(|todo| todo.id.clone())
        .collect()
}

pub fn split_welcome_message(message: &str) -> Vec<&str> {
    message.split(SPACE_GUIDE_WELCOME_MENTION).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todo(id: &str, channel_id: &str, action: u8) -> SpaceGuideTodo {
        SpaceGuideTodo {
            id: id.into(),
            title: id.into(),
            channel_id: channel_id.into(),
            action,
            ..SpaceGuideTodo::default()
        }
    }

    fn guide() -> SpaceGuide {
        SpaceGuide {
            enabled: true,
            todos: vec![
                todo("1", "a", SPACE_GUIDE_TODO_ACTION_VIEW),
                todo("2", "a", SPACE_GUIDE_TODO_ACTION_CHAT),
                todo("3", "b", SPACE_GUIDE_TODO_ACTION_VIEW),
            ],
            completed_todo_ids: vec!["3".into()],
            ..SpaceGuide::default()
        }
    }

    #[test]
    fn pending_todos_match_channel_action_and_skip_done() {
        let guide = guide();
        assert_eq!(
            pending_guide_todos(Some(&guide), "a", SPACE_GUIDE_TODO_ACTION_VIEW),
            vec!["1".to_owned()]
        );
        assert!(pending_guide_todos(Some(&guide), "b", SPACE_GUIDE_TODO_ACTION_VIEW).is_empty());
        let disabled = SpaceGuide {
            enabled: false,
            ..guide
        };
        assert!(pending_guide_todos(Some(&disabled), "a", SPACE_GUIDE_TODO_ACTION_VIEW).is_empty());
    }

    #[test]
    fn marking_todos_updates_progress_once() {
        let mut guide = guide();
        assert_eq!(
            space_guide_progress(&guide, None),
            GuideProgress { done: 1, total: 3 }
        );
        mark_todos_done(&mut guide, &["1".into(), "1".into(), "3".into()]);
        assert_eq!(
            space_guide_progress(&guide, None),
            GuideProgress { done: 2, total: 3 }
        );
        assert!(space_guide_progress(&guide, None).shows_get_started());
        mark_todos_done(&mut guide, &["2".into()]);
        assert!(!space_guide_progress(&guide, None).shows_get_started());
    }

    #[test]
    fn rules_todo_counts_toward_progress() {
        let guide = guide();
        let pending = guide_rules_todo(true, mutualzz_protocol::MEMBER_FLAG_PENDING_RULES);
        assert_eq!(pending, Some(GuideRulesTodo { done: false }));
        assert_eq!(
            space_guide_progress(&guide, pending),
            GuideProgress { done: 1, total: 4 }
        );
        let accepted = guide_rules_todo(true, 0);
        assert_eq!(
            space_guide_progress(&guide, accepted),
            GuideProgress { done: 2, total: 4 }
        );
        assert_eq!(
            guide_rules_todo(false, mutualzz_protocol::MEMBER_FLAG_PENDING_RULES),
            None
        );
    }

    #[test]
    fn welcome_message_splits_on_the_mention() {
        assert_eq!(
            split_welcome_message("Hi [@username], welcome [@username]!"),
            vec!["Hi ", ", welcome ", "!"]
        );
    }
}
