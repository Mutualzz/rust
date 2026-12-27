use std::path::PathBuf;

use mutualzz_protocol::Channel;
use serde::Serialize;

use crate::onboarding_draft::{
    everyone_can_send, everyone_can_view, is_onboarding_channel, new_draft_key, space_channels,
};
use crate::permissions::{PERMISSION_MANAGE_SPACE, has_permission, member_base_permissions};
use crate::space_guide::{SPACE_GUIDE_TODO_ACTION_CHAT, SPACE_GUIDE_TODO_ACTION_VIEW, SpaceGuide};
use crate::state::ClientState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideTodoDraft {
    pub key: String,
    pub id: Option<String>,
    pub title: String,
    pub channel_id: Option<String>,
    pub action: u8,
    pub emoji_unicode: Option<String>,
    pub emoji_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideResourceDraft {
    pub key: String,
    pub id: Option<String>,
    pub channel_id: Option<String>,
    pub title: String,
    pub description: String,
    pub image: Option<String>,
    pub file: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideDraft {
    pub enabled: bool,
    pub welcome_author_id: Option<String>,
    pub welcome_message: String,
    pub todos: Vec<GuideTodoDraft>,
    pub resources: Vec<GuideResourceDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideTodoBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub title: String,
    pub channel_id: String,
    pub action: u8,
    pub emoji_unicode: Option<String>,
    pub emoji_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideResourceBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub channel_id: String,
    pub title: String,
    pub description: Option<String>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideBody {
    pub enabled: bool,
    pub welcome_author_id: Option<String>,
    pub welcome_message: String,
    pub todos: Vec<GuideTodoBody>,
    pub resources: Vec<GuideResourceBody>,
}

pub fn empty_todo() -> GuideTodoDraft {
    GuideTodoDraft {
        key: new_draft_key(),
        id: None,
        title: String::new(),
        channel_id: None,
        action: SPACE_GUIDE_TODO_ACTION_VIEW,
        emoji_unicode: None,
        emoji_id: None,
    }
}

pub fn empty_resource() -> GuideResourceDraft {
    GuideResourceDraft {
        key: new_draft_key(),
        id: None,
        channel_id: None,
        title: String::new(),
        description: String::new(),
        image: None,
        file: None,
    }
}

pub fn to_guide_draft(guide: &SpaceGuide) -> GuideDraft {
    GuideDraft {
        enabled: guide.enabled,
        welcome_author_id: guide.welcome_author_id.clone(),
        welcome_message: guide.welcome_message.clone(),
        todos: guide
            .todos
            .iter()
            .map(|todo| GuideTodoDraft {
                key: todo.id.clone(),
                id: Some(todo.id.clone()),
                title: todo.title.clone(),
                channel_id: Some(todo.channel_id.clone()),
                action: todo.action,
                emoji_unicode: todo.emoji_unicode.clone(),
                emoji_id: todo.emoji_id.clone(),
            })
            .collect(),
        resources: guide
            .resources
            .iter()
            .map(|resource| GuideResourceDraft {
                key: resource.id.clone(),
                id: Some(resource.id.clone()),
                channel_id: Some(resource.channel_id.clone()),
                title: resource.title.clone(),
                description: resource.description.clone().unwrap_or_default(),
                image: resource.image.clone(),
                file: None,
            })
            .collect(),
    }
}

pub fn is_todo_complete(todo: &GuideTodoDraft) -> bool {
    !todo.title.trim().is_empty() && todo.channel_id.is_some()
}

pub fn is_resource_complete(resource: &GuideResourceDraft) -> bool {
    !resource.title.trim().is_empty() && resource.channel_id.is_some()
}

pub fn is_welcome_ready(draft: &GuideDraft) -> bool {
    draft.welcome_author_id.is_some() && !draft.welcome_message.trim().is_empty()
}

pub fn to_guide_body(draft: &GuideDraft) -> GuideBody {
    GuideBody {
        enabled: draft.enabled,
        welcome_author_id: draft.welcome_author_id.clone(),
        welcome_message: draft.welcome_message.trim().to_owned(),
        todos: draft
            .todos
            .iter()
            .map(|todo| GuideTodoBody {
                id: todo.id.clone(),
                title: todo.title.trim().to_owned(),
                channel_id: todo.channel_id.clone().unwrap_or_default(),
                action: todo.action,
                emoji_unicode: todo.emoji_unicode.clone(),
                emoji_id: todo.emoji_id.clone(),
            })
            .collect(),
        resources: draft
            .resources
            .iter()
            .map(|resource| GuideResourceBody {
                id: resource.id.clone(),
                channel_id: resource.channel_id.clone().unwrap_or_default(),
                title: resource.title.trim().to_owned(),
                description: Some(resource.description.trim().to_owned())
                    .filter(|description| !description.is_empty()),
                image: resource.image.clone(),
            })
            .collect(),
    }
}

pub fn same_guide_draft(first: &GuideDraft, second: &GuideDraft) -> bool {
    to_guide_body(first) == to_guide_body(second)
        && first
            .resources
            .iter()
            .all(|resource| resource.file.is_none())
        && second
            .resources
            .iter()
            .all(|resource| resource.file.is_none())
}

pub fn resource_image_files(draft: &GuideDraft) -> Vec<(usize, PathBuf)> {
    draft
        .resources
        .iter()
        .enumerate()
        .filter_map(|(index, resource)| resource.file.clone().map(|file| (index, file)))
        .collect()
}

pub fn space_channels_in_tree_order<'state>(
    state: &'state ClientState,
    space_id: &str,
) -> Vec<&'state Channel> {
    let channels = space_channels(state, space_id);
    let by_position = |first: &&Channel, second: &&Channel| first.position.cmp(&second.position);
    let mut top_level: Vec<&Channel> = channels
        .iter()
        .copied()
        .filter(|channel| {
            channel
                .parent_id
                .as_deref()
                .is_none_or(|parent_id| !channels.iter().any(|parent| parent.id == parent_id))
        })
        .collect();
    top_level.sort_by(by_position);
    let mut ordered = Vec::with_capacity(channels.len());
    for parent in top_level {
        ordered.push(parent);
        let mut children: Vec<&Channel> = channels
            .iter()
            .copied()
            .filter(|channel| channel.parent_id.as_deref() == Some(parent.id.as_str()))
            .collect();
        children.sort_by(by_position);
        ordered.extend(children);
    }
    ordered
}

pub fn guide_todo_channels<'state>(
    state: &'state ClientState,
    space_id: &str,
    action: u8,
) -> Vec<&'state Channel> {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return Vec::new();
    };
    space_channels_in_tree_order(state, space_id)
        .into_iter()
        .filter(|channel| {
            is_onboarding_channel(channel)
                && if action == SPACE_GUIDE_TODO_ACTION_CHAT {
                    everyone_can_send(state, space, channel)
                } else {
                    everyone_can_view(state, space, channel)
                }
        })
        .collect()
}

pub fn guide_resource_channels<'state>(
    state: &'state ClientState,
    space_id: &str,
) -> Vec<&'state Channel> {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return Vec::new();
    };
    space_channels_in_tree_order(state, space_id)
        .into_iter()
        .filter(|channel| {
            is_onboarding_channel(channel)
                && everyone_can_view(state, space, channel)
                && !everyone_can_send(state, space, channel)
        })
        .collect()
}

pub fn guide_welcome_author_ids(state: &ClientState, space_id: &str) -> Vec<String> {
    let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
        return Vec::new();
    };
    let members = state.known_space_members(space_id);
    let mut ids: Vec<String> = Vec::new();
    if let Some(owner_id) = space.owner_id.as_deref()
        && members.iter().any(|member| member.user_id == owner_id)
    {
        ids.push(owner_id.to_owned());
    }
    for member in &members {
        if ids.contains(&member.user_id) {
            continue;
        }
        let bits = member_base_permissions(space, &member.user_id, &member.role_ids);
        if has_permission(bits, PERMISSION_MANAGE_SPACE) {
            ids.push(member.user_id.clone());
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space_guide::{SpaceGuideResource, SpaceGuideTodo};

    fn saved_guide() -> SpaceGuide {
        SpaceGuide {
            space_id: "1".into(),
            enabled: true,
            welcome_author_id: Some("2".into()),
            welcome_message: "Hi [@username]".into(),
            todos: vec![SpaceGuideTodo {
                id: "10".into(),
                title: "Say hi".into(),
                channel_id: "20".into(),
                action: SPACE_GUIDE_TODO_ACTION_CHAT,
                emoji_unicode: Some("👋".into()),
                emoji_id: None,
            }],
            resources: vec![SpaceGuideResource {
                id: "11".into(),
                channel_id: "21".into(),
                title: "Rules".into(),
                description: None,
                image: Some("hash".into()),
            }],
            completed_todo_ids: Vec::new(),
        }
    }

    #[test]
    fn a_saved_guide_round_trips_without_changes() {
        let guide = saved_guide();
        let draft = to_guide_draft(&guide);
        assert!(same_guide_draft(&draft, &to_guide_draft(&guide)));
        let body = to_guide_body(&draft);
        assert_eq!(body.todos[0].id.as_deref(), Some("10"));
        assert_eq!(body.resources[0].description, None);
        assert_eq!(body.resources[0].image.as_deref(), Some("hash"));
    }

    #[test]
    fn whitespace_only_edits_are_not_changes() {
        let guide = saved_guide();
        let baseline = to_guide_draft(&guide);
        let mut draft = baseline.clone();
        draft.welcome_message = "  Hi [@username]  ".into();
        draft.resources[0].description = "   ".into();
        assert!(same_guide_draft(&draft, &baseline));
    }

    #[test]
    fn a_picked_resource_image_is_always_a_change() {
        let baseline = to_guide_draft(&saved_guide());
        let mut draft = baseline.clone();
        draft.resources[0].file = Some(PathBuf::from("image.png"));
        assert!(!same_guide_draft(&draft, &baseline));
        assert_eq!(
            resource_image_files(&draft),
            vec![(0, PathBuf::from("image.png"))]
        );
    }

    #[test]
    fn new_items_serialize_without_an_id() {
        let mut draft = to_guide_draft(&saved_guide());
        let mut todo = empty_todo();
        todo.title = " Read ".into();
        todo.channel_id = Some("22".into());
        draft.todos.push(todo);
        let body = serde_json::to_value(to_guide_body(&draft)).unwrap();
        let added = &body["todos"][1];
        assert!(added.get("id").is_none());
        assert_eq!(added["title"], "Read");
        assert_eq!(added["emojiId"], serde_json::Value::Null);
    }

    #[test]
    fn completeness_needs_a_title_and_a_channel() {
        let mut todo = empty_todo();
        assert!(!is_todo_complete(&todo));
        todo.title = "Hi".into();
        assert!(!is_todo_complete(&todo));
        todo.channel_id = Some("1".into());
        assert!(is_todo_complete(&todo));
        let mut resource = empty_resource();
        resource.title = "  ".into();
        resource.channel_id = Some("1".into());
        assert!(!is_resource_complete(&resource));
    }
}
