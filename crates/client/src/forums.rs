use std::cmp::Ordering;

use crate::markdown::{MarkdownBlock, MarkdownInline};
use mutualzz_protocol::{
    Attachment, Channel, Expression, Forum, ForumLayout, ForumSortOrder, ForumTag, Message,
    ReactionEmoji,
};

pub const FORUM_POST_TITLE_MAX_LENGTH: usize = 100;
pub const FORUM_POST_CONTENT_MAX_LENGTH: usize = 4000;
pub const FORUM_POST_MAX_ATTACHMENTS: usize = 10;

pub fn forum_emoji_to_reaction(
    expressions: &[Expression],
    emoji_id: Option<&str>,
    emoji_name: Option<&str>,
) -> Option<ReactionEmoji> {
    if let Some(emoji_id) = emoji_id {
        return expressions
            .iter()
            .find(|expression| expression.id == emoji_id)
            .map(|expression| ReactionEmoji::Expression {
                expression: expression.clone(),
            });
    }
    emoji_name.map(|value| ReactionEmoji::Unicode {
        value: value.to_owned(),
    })
}

pub fn toggle_tag(selected: &[String], tag_id: &str) -> Vec<String> {
    if selected.iter().any(|selected_id| selected_id == tag_id) {
        selected
            .iter()
            .filter(|selected_id| *selected_id != tag_id)
            .cloned()
            .collect()
    } else {
        let mut next = selected.to_vec();
        next.push(tag_id.to_owned());
        next
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagPickerEntry {
    pub tag: ForumTag,
    pub selected: bool,
    pub disabled: bool,
}

pub fn tag_picker_entries(
    tags: &[ForumTag],
    value: &[String],
    can_use_moderated: bool,
    initial_value: &[String],
    max: usize,
) -> Vec<TagPickerEntry> {
    tags.iter()
        .filter_map(|tag| {
            let was_applied = initial_value.contains(&tag.id);
            if tag.moderated && !can_use_moderated && !was_applied {
                return None;
            }
            let selected = value.contains(&tag.id);
            let removal_locked = tag.moderated && !can_use_moderated && was_applied;
            Some(TagPickerEntry {
                tag: tag.clone(),
                selected,
                disabled: removal_locked || (!selected && value.len() >= max),
            })
        })
        .collect()
}

fn snowflake_order(first: &str, second: &str) -> Ordering {
    first
        .len()
        .cmp(&second.len())
        .then_with(|| first.cmp(second))
}

fn last_activity(post: &Channel) -> &str {
    post.thread
        .as_ref()
        .map_or("", |thread| thread.last_activity_at.as_str())
}

fn archived_at(post: &Channel) -> &str {
    post.thread
        .as_ref()
        .and_then(|thread| thread.archived_at.as_deref())
        .unwrap_or("")
}

pub fn visible_forum_posts<'state>(
    posts: Vec<&'state Channel>,
    search: &str,
    selected_tag_ids: &[String],
    sort_order: ForumSortOrder,
) -> Vec<&'state Channel> {
    let query = search.trim().to_lowercase();
    let mut visible: Vec<&Channel> = posts
        .into_iter()
        .filter(|post| {
            selected_tag_ids.is_empty()
                || post
                    .applied_tag_ids()
                    .iter()
                    .any(|tag_id| selected_tag_ids.contains(tag_id))
        })
        .filter(|post| {
            query.is_empty()
                || post
                    .name
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&query)
        })
        .collect();
    visible.sort_by(|first, second| {
        if first.is_pinned_post() != second.is_pinned_post() {
            return if first.is_pinned_post() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        if first.thread_archived() != second.thread_archived() {
            return if first.thread_archived() {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        if first.thread_archived() && second.thread_archived() {
            return archived_at(second).cmp(archived_at(first));
        }
        match sort_order {
            ForumSortOrder::CreationDate => snowflake_order(&second.id, &first.id),
            ForumSortOrder::LatestActivity => last_activity(second).cmp(last_activity(first)),
        }
    });
    visible
}

pub fn oldest_archived_at(posts: &[&Channel]) -> Option<String> {
    posts
        .iter()
        .filter(|post| post.thread_archived())
        .filter_map(|post| post.thread.as_ref()?.archived_at.clone())
        .min()
}

pub fn forum_post_thumbnail(message: Option<&Message>) -> Option<&Attachment> {
    message?.attachments.iter().find(|attachment| {
        attachment.content_type.starts_with("image/")
            && !attachment.spoiler
            && !attachment.is_nsfw()
            && attachment.nsfw_status().is_none()
            && !attachment.url.is_empty()
    })
}

pub fn forum_post_reply_count(post: &Channel) -> u32 {
    post.thread
        .as_ref()
        .map_or(1, |thread| thread.message_count)
        .saturating_sub(1)
}

pub fn forum_post_preview(content: Option<&str>) -> Option<String> {
    let content = content?;
    if content.is_empty() {
        return None;
    }
    let mut preview = String::with_capacity(content.len());
    for (index, line) in content.split('\n').enumerate() {
        if index > 0 {
            let trimmed_end = preview.trim_end().len();
            preview.truncate(trimmed_end);
            preview.push(' ');
            preview.push_str(line.trim_start());
        } else {
            preview.push_str(line);
        }
    }
    Some(preview)
}

pub fn forum_preview_blocks(
    author_name: &str,
    author_color: Option<String>,
    preview: Option<Vec<MarkdownBlock>>,
) -> Vec<MarkdownBlock> {
    let label = MarkdownInline::AuthorLabel {
        color: author_color,
        children: vec![MarkdownInline::Text(author_name.to_owned())],
    };
    let mut blocks = preview.unwrap_or_default();
    let mut lead = vec![label];
    if !blocks.is_empty() {
        lead.push(MarkdownInline::Text(": ".to_owned()));
    }
    match blocks.first_mut() {
        Some(MarkdownBlock::Paragraph(inlines) | MarkdownBlock::Inline(inlines)) => {
            lead.append(inlines);
            *inlines = lead;
        }
        _ => blocks.insert(0, MarkdownBlock::Inline(lead)),
    }
    blocks
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForumSettingsTag {
    pub key: String,
    pub id: Option<String>,
    pub name: String,
    pub emoji_id: Option<String>,
    pub emoji_name: Option<String>,
    pub moderated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForumReactionValue {
    pub emoji_id: Option<String>,
    pub emoji_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForumSettingsDraft {
    pub default_reaction: Option<ForumReactionValue>,
    pub default_sort_order: ForumSortOrder,
    pub default_layout: ForumLayout,
    pub default_thread_rate_limit_per_user: u32,
    pub require_tag: bool,
    pub tags: Vec<ForumSettingsTag>,
}

pub fn forum_settings_draft(forum: Option<&Forum>, require_tag: bool) -> ForumSettingsDraft {
    let Some(forum) = forum else {
        return ForumSettingsDraft {
            require_tag,
            ..ForumSettingsDraft::default()
        };
    };
    let has_reaction =
        forum.default_reaction_emoji_id.is_some() || forum.default_reaction_emoji_name.is_some();
    ForumSettingsDraft {
        default_reaction: has_reaction.then(|| ForumReactionValue {
            emoji_id: forum.default_reaction_emoji_id.clone(),
            emoji_name: forum.default_reaction_emoji_name.clone(),
        }),
        default_sort_order: forum.default_sort_order,
        default_layout: forum.default_layout,
        default_thread_rate_limit_per_user: forum.default_thread_rate_limit_per_user,
        require_tag,
        tags: forum
            .sorted_tags()
            .into_iter()
            .map(|tag| ForumSettingsTag {
                key: tag.id.clone(),
                id: Some(tag.id),
                name: tag.name,
                emoji_id: tag.emoji_id,
                emoji_name: tag.emoji_name,
                moderated: tag.moderated,
            })
            .collect(),
    }
}

pub fn forum_settings_tags_valid(tags: &[ForumSettingsTag]) -> bool {
    let names: Vec<String> = tags
        .iter()
        .map(|tag| tag.name.trim().to_lowercase())
        .collect();
    let unique: std::collections::HashSet<&String> = names.iter().collect();
    names.iter().all(|name| !name.is_empty()) && unique.len() == names.len()
}

pub fn forum_settings_patch(draft: &ForumSettingsDraft) -> serde_json::Value {
    serde_json::json!({
        "defaultReactionEmoji": draft.default_reaction.as_ref().map(|reaction| {
            serde_json::json!({ "id": reaction.emoji_id, "name": reaction.emoji_name })
        }),
        "defaultSortOrder": u8::from(draft.default_sort_order),
        "defaultLayout": u8::from(draft.default_layout),
        "defaultThreadRateLimitPerUser": draft.default_thread_rate_limit_per_user,
        "requireTag": draft.require_tag,
        "tags": draft.tags.iter().map(|tag| {
            serde_json::json!({
                "id": tag.id,
                "name": tag.name.trim(),
                "emojiId": tag.emoji_id,
                "emojiName": tag.emoji_name,
                "moderated": tag.moderated,
            })
        }).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forum_settings_tags_need_unique_names() {
        let tag = |key: &str, name: &str| ForumSettingsTag {
            key: key.to_owned(),
            id: None,
            name: name.to_owned(),
            emoji_id: None,
            emoji_name: None,
            moderated: false,
        };
        assert!(forum_settings_tags_valid(&[
            tag("a", "Bug"),
            tag("b", "Idea")
        ]));
        assert!(!forum_settings_tags_valid(&[
            tag("a", "Bug"),
            tag("b", " bug ")
        ]));
        assert!(!forum_settings_tags_valid(&[tag("a", "  ")]));
    }

    #[test]
    fn forum_settings_patch_matches_the_server_shape() {
        let draft = ForumSettingsDraft {
            default_reaction: Some(ForumReactionValue {
                emoji_id: None,
                emoji_name: Some("👍".to_owned()),
            }),
            default_layout: ForumLayout::Gallery,
            require_tag: true,
            tags: vec![ForumSettingsTag {
                key: "new-1".to_owned(),
                id: None,
                name: " Bug ".to_owned(),
                emoji_id: None,
                emoji_name: None,
                moderated: true,
            }],
            ..ForumSettingsDraft::default()
        };
        let patch = forum_settings_patch(&draft);
        assert_eq!(patch["defaultReactionEmoji"]["name"], "👍");
        assert_eq!(patch["defaultLayout"], 1);
        assert_eq!(patch["requireTag"], true);
        assert_eq!(patch["tags"][0]["name"], "Bug");
        assert!(patch["tags"][0]["id"].is_null());
    }

    #[test]
    fn preview_blocks_start_with_the_author() {
        let blocks = forum_preview_blocks(
            "Ann",
            Some("#ff0000".to_owned()),
            Some(vec![MarkdownBlock::Paragraph(vec![MarkdownInline::Text(
                "hello".to_owned(),
            )])]),
        );
        assert_eq!(
            blocks,
            vec![MarkdownBlock::Paragraph(vec![
                MarkdownInline::AuthorLabel {
                    color: Some("#ff0000".to_owned()),
                    children: vec![MarkdownInline::Text("Ann".to_owned())],
                },
                MarkdownInline::Text(": ".to_owned()),
                MarkdownInline::Text("hello".to_owned()),
            ])]
        );
        assert_eq!(
            forum_preview_blocks("Ann", None, None),
            vec![MarkdownBlock::Inline(vec![MarkdownInline::AuthorLabel {
                color: None,
                children: vec![MarkdownInline::Text("Ann".to_owned())],
            }])]
        );
    }

    #[test]
    fn previews_collapse_newlines_with_their_whitespace() {
        assert_eq!(
            forum_post_preview(Some("first  \n\n   second\nthird")).as_deref(),
            Some("first second third")
        );
        assert_eq!(forum_post_preview(Some("")), None);
        assert_eq!(forum_post_preview(None), None);
    }
    use serde_json::json;

    fn post(id: &str, flags: u64, archived: bool, activity: &str, tags: &[&str]) -> Channel {
        serde_json::from_value(json!({
            "id": id, "type": 5, "position": 0, "spaceId": "1", "parentId": "9",
            "name": format!("Topic {id}"), "flags": flags.to_string(),
            "thread": {
                "archived": archived, "archivedAt": archived.then_some(activity),
                "autoArchiveMinutes": 4320, "locked": false, "invitable": true,
                "messageCount": 1, "memberCount": 1, "lastActivityAt": activity,
                "appliedTagIds": tags
            }
        }))
        .unwrap()
    }

    fn tag(id: &str, moderated: bool) -> ForumTag {
        ForumTag {
            id: id.to_owned(),
            name: id.to_owned(),
            emoji_id: None,
            emoji_name: None,
            moderated,
            position: 0,
        }
    }

    #[test]
    fn pinned_topics_come_first_and_archived_ones_last() {
        let pinned = post("1", 1 << 3, false, "2026-12-01T00:00:00Z", &[]);
        let fresh = post("2", 0, false, "2026-12-13T00:00:00Z", &[]);
        let old = post("3", 0, false, "2026-12-02T00:00:00Z", &[]);
        let archived = post("4", 0, true, "2026-12-14T00:00:00Z", &[]);
        let order: Vec<&str> = visible_forum_posts(
            vec![&archived, &old, &fresh, &pinned],
            "",
            &[],
            ForumSortOrder::LatestActivity,
        )
        .into_iter()
        .map(|post| post.id.as_str())
        .collect();
        assert_eq!(order, ["1", "2", "3", "4"]);
        let by_creation: Vec<&str> =
            visible_forum_posts(vec![&old, &fresh], "", &[], ForumSortOrder::CreationDate)
                .into_iter()
                .map(|post| post.id.as_str())
                .collect();
        assert_eq!(by_creation, ["3", "2"]);
    }

    #[test]
    fn topics_filter_by_any_selected_tag_and_title() {
        let tagged = post("1", 0, false, "2026-12-01T00:00:00Z", &["10"]);
        let other = post("2", 0, false, "2026-12-01T00:00:00Z", &["11"]);
        let filtered = visible_forum_posts(
            vec![&tagged, &other],
            "",
            &["10".to_owned()],
            ForumSortOrder::LatestActivity,
        );
        assert_eq!(filtered.len(), 1);
        let searched = visible_forum_posts(
            vec![&tagged, &other],
            "topic 2",
            &[],
            ForumSortOrder::LatestActivity,
        );
        assert_eq!(searched[0].id, "2");
    }

    #[test]
    fn moderated_tags_follow_the_picker_rules() {
        let tags = [tag("1", false), tag("2", true), tag("3", true)];
        let entries = tag_picker_entries(&tags, &["3".to_owned()], false, &["3".to_owned()], 5);
        assert_eq!(entries.len(), 2);
        assert!(entries[1].disabled && entries[1].selected);
        let full = tag_picker_entries(&tags, &["1".to_owned()], true, &[], 1);
        assert!(!full[0].disabled);
        assert!(full[1].disabled);
    }

    #[test]
    fn toggling_a_tag_adds_or_removes_it() {
        assert_eq!(toggle_tag(&[], "1"), ["1"]);
        assert!(toggle_tag(&["1".to_owned()], "1").is_empty());
    }
}
