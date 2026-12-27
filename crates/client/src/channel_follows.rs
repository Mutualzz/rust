use std::collections::{HashMap, HashSet};

use mutualzz_protocol::{Channel, ChannelFollow, ChannelType, SpaceChannelFollows};
use serde_json::{Value, json};

use crate::ClientState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowChange {
    pub channel_id: String,
    pub followed: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowsPatch {
    pub hide_unfollowed: Option<bool>,
    pub changes: Vec<FollowChange>,
}

impl FollowsPatch {
    pub fn to_body(&self) -> Value {
        let mut body = serde_json::Map::new();
        if let Some(hide_unfollowed) = self.hide_unfollowed {
            body.insert("hideUnfollowed".into(), json!(hide_unfollowed));
        }
        if !self.changes.is_empty() {
            body.insert(
                "follows".into(),
                Value::Array(
                    self.changes
                        .iter()
                        .map(|change| {
                            json!({ "channelId": change.channel_id, "followed": change.followed })
                        })
                        .collect(),
                ),
            );
        }
        Value::Object(body)
    }
}

pub fn is_channel_followed(
    follows: &[ChannelFollow],
    channel_id: &str,
    parent_id: Option<&str>,
) -> bool {
    let lookup = |id: &str| {
        follows
            .iter()
            .find(|follow| follow.channel_id == id)
            .map(|follow| follow.followed)
    };
    lookup(channel_id)
        .or_else(|| parent_id.and_then(lookup))
        .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseChannelGroup {
    pub category_id: Option<String>,
    pub channel_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryFollowState {
    pub followed: bool,
    pub indeterminate: bool,
}

pub fn show_all_channels_patch(show_all: bool) -> FollowsPatch {
    FollowsPatch {
        hide_unfollowed: Some(!show_all),
        changes: Vec::new(),
    }
}

impl ClientState {
    pub fn browse_channel_groups(&self, space_id: &str) -> Vec<BrowseChannelGroup> {
        let by_position =
            |first: &&Channel, second: &&Channel| first.position.cmp(&second.position);
        let space_channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| channel.space_id.as_deref() == Some(space_id))
            .collect();
        let listed: Vec<&Channel> = space_channels
            .iter()
            .copied()
            .filter(|channel| {
                !channel.is_thread()
                    && channel.channel_type != ChannelType::Category
                    && self.can_view_channel(&channel.id)
            })
            .collect();
        let mut uncategorized: Vec<&Channel> = listed
            .iter()
            .copied()
            .filter(|channel| channel.parent_id.is_none())
            .collect();
        uncategorized.sort_by(by_position);
        let mut categories: Vec<&Channel> = space_channels
            .iter()
            .copied()
            .filter(|channel| channel.channel_type == ChannelType::Category)
            .collect();
        categories.sort_by(by_position);
        let mut groups = Vec::new();
        if !uncategorized.is_empty() {
            groups.push(BrowseChannelGroup {
                category_id: None,
                channel_ids: uncategorized
                    .iter()
                    .map(|channel| channel.id.clone())
                    .collect(),
            });
        }
        for category in categories {
            let mut children: Vec<&Channel> = listed
                .iter()
                .copied()
                .filter(|channel| channel.parent_id.as_deref() == Some(category.id.as_str()))
                .collect();
            if children.is_empty() && !self.can_view_channel(&category.id) {
                continue;
            }
            children.sort_by(by_position);
            groups.push(BrowseChannelGroup {
                category_id: Some(category.id.clone()),
                channel_ids: children.iter().map(|channel| channel.id.clone()).collect(),
            });
        }
        groups
    }

    pub fn category_follow_state(
        &self,
        space_id: &str,
        category_id: &str,
        channel_ids: &[String],
    ) -> CategoryFollowState {
        if !self.hides_unfollowed_channels(space_id) {
            return CategoryFollowState {
                followed: true,
                indeterminate: false,
            };
        }
        let followed_children = channel_ids
            .iter()
            .filter(|channel_id| self.is_channel_followed(space_id, channel_id))
            .count();
        let followed = if channel_ids.is_empty() {
            self.is_channel_followed(space_id, category_id)
        } else {
            followed_children == channel_ids.len()
        };
        CategoryFollowState {
            followed,
            indeterminate: followed_children > 0 && !followed,
        }
    }

    pub fn space_channel_follows(&self, space_id: &str) -> SpaceChannelFollows {
        self.space_channel_follows
            .get(space_id)
            .cloned()
            .unwrap_or_else(|| SpaceChannelFollows {
                space_id: space_id.to_owned(),
                ..SpaceChannelFollows::default()
            })
    }

    pub fn hides_unfollowed_channels(&self, space_id: &str) -> bool {
        self.space_channel_follows
            .get(space_id)
            .is_some_and(|follows| follows.hide_unfollowed)
    }

    pub fn own_channel_follow(&self, space_id: &str, channel_id: &str) -> Option<bool> {
        self.space_channel_follows
            .get(space_id)
            .and_then(|follows| {
                follows
                    .follows
                    .iter()
                    .find(|follow| follow.channel_id == channel_id)
                    .map(|follow| follow.followed)
            })
    }

    fn follow_target(&self, channel: &Channel) -> (String, Option<String>) {
        if channel.is_thread()
            && let Some(parent_id) = channel.parent_id.as_deref()
        {
            let grandparent = self
                .channels
                .get(parent_id)
                .and_then(|parent| parent.parent_id.clone());
            return (parent_id.to_owned(), grandparent);
        }
        (channel.id.clone(), channel.parent_id.clone())
    }

    pub fn is_channel_followed(&self, space_id: &str, channel_id: &str) -> bool {
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        let (target_id, parent_id) = self.follow_target(channel);
        self.space_channel_follows
            .get(space_id)
            .is_some_and(|follows| {
                is_channel_followed(&follows.follows, &target_id, parent_id.as_deref())
            })
    }

    pub fn is_channel_hidden_by_follows(&self, space_id: &str, channel_id: &str) -> bool {
        if !self.hides_unfollowed_channels(space_id) {
            return false;
        }
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        if channel.channel_type == ChannelType::Category {
            return false;
        }
        !self.is_channel_followed(space_id, channel_id)
    }

    pub fn channel_list_channels(
        &self,
        space_id: &str,
        collapsed_categories: &HashSet<String>,
        previewed_channel_id: Option<&str>,
    ) -> Vec<&Channel> {
        let flattened = self.flattened_space_channels(space_id, collapsed_categories);
        if !self.hides_unfollowed_channels(space_id) {
            return flattened;
        }
        let previewed_list_id = previewed_channel_id.and_then(|channel_id| {
            self.channels.get(channel_id).map(|channel| {
                if channel.is_thread() {
                    channel
                        .parent_id
                        .clone()
                        .unwrap_or_else(|| channel.id.clone())
                } else {
                    channel.id.clone()
                }
            })
        });
        let shown_children: HashSet<String> = self
            .flattened_space_channels(space_id, &HashSet::new())
            .into_iter()
            .filter(|channel| channel.channel_type != ChannelType::Category)
            .filter(|channel| {
                previewed_list_id.as_deref() == Some(channel.id.as_str())
                    || !self.is_channel_hidden_by_follows(space_id, &channel.id)
            })
            .filter_map(|channel| channel.parent_id.clone())
            .collect();
        flattened
            .into_iter()
            .filter(|channel| {
                if channel.channel_type == ChannelType::Category {
                    return shown_children.contains(&channel.id)
                        || self.is_channel_followed(space_id, &channel.id);
                }
                previewed_list_id.as_deref() == Some(channel.id.as_str())
                    || !self.is_channel_hidden_by_follows(space_id, &channel.id)
            })
            .collect()
    }

    pub fn space_has_unread(&self, space_id: &str) -> bool {
        self.channels_in_space(space_id).into_iter().any(|channel| {
            !self.is_channel_hidden_by_follows(space_id, &channel.id)
                && self.channel_is_unread(channel)
        })
    }

    pub fn channel_follow_patch(
        &self,
        space_id: &str,
        channel_id: &str,
        followed: bool,
    ) -> FollowsPatch {
        let mut changes = vec![FollowChange {
            channel_id: channel_id.to_owned(),
            followed: Some(followed),
        }];
        let is_category = self
            .channels
            .get(channel_id)
            .is_some_and(|channel| channel.channel_type == ChannelType::Category);
        if is_category {
            for child in self.channels.values() {
                if child.space_id.as_deref() != Some(space_id)
                    || child.parent_id.as_deref() != Some(channel_id)
                    || child.is_thread()
                {
                    continue;
                }
                if self.own_channel_follow(space_id, &child.id).is_some() {
                    changes.push(FollowChange {
                        channel_id: child.id.clone(),
                        followed: None,
                    });
                }
            }
        }
        FollowsPatch {
            hide_unfollowed: (!followed && !self.hides_unfollowed_channels(space_id))
                .then_some(true),
            changes,
        }
    }

    pub fn apply_channel_follows_patch(&mut self, space_id: &str, patch: &FollowsPatch) {
        let current = self.space_channel_follows(space_id);
        let mut follows_by_id: HashMap<String, bool> = current
            .follows
            .iter()
            .map(|follow| (follow.channel_id.clone(), follow.followed))
            .collect();
        let mut order: Vec<String> = current
            .follows
            .iter()
            .map(|follow| follow.channel_id.clone())
            .collect();
        if patch.hide_unfollowed == Some(true) && follows_by_id.is_empty() {
            let mut seeded: Vec<&Channel> = self
                .channels
                .values()
                .filter(|channel| channel.space_id.as_deref() == Some(space_id))
                .filter(|channel| !channel.is_thread())
                .filter(|channel| {
                    channel.channel_type == ChannelType::Category || channel.parent_id.is_none()
                })
                .collect();
            seeded.sort_by_key(|channel| channel.position);
            for channel in seeded {
                follows_by_id.insert(channel.id.clone(), true);
                order.push(channel.id.clone());
            }
        }
        for change in &patch.changes {
            match change.followed {
                Some(followed) => {
                    if follows_by_id
                        .insert(change.channel_id.clone(), followed)
                        .is_none()
                    {
                        order.push(change.channel_id.clone());
                    }
                }
                None => {
                    follows_by_id.remove(&change.channel_id);
                }
            }
        }
        let follows = order
            .into_iter()
            .filter_map(|channel_id| {
                follows_by_id
                    .remove(&channel_id)
                    .map(|followed| ChannelFollow {
                        channel_id,
                        followed,
                    })
            })
            .collect();
        self.space_channel_follows.insert(
            space_id.to_owned(),
            SpaceChannelFollows {
                space_id: space_id.to_owned(),
                hide_unfollowed: patch.hide_unfollowed.unwrap_or(current.hide_unfollowed),
                follows,
            },
        );
    }

    pub fn restore_channel_follows(
        &mut self,
        space_id: &str,
        previous: Option<SpaceChannelFollows>,
    ) {
        match previous {
            Some(follows) => {
                self.space_channel_follows
                    .insert(space_id.to_owned(), follows);
            }
            None => {
                self.space_channel_follows.remove(space_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: u8 = 0;
    const CATEGORY: u8 = 2;

    fn channel(id: &str, channel_type: u8, parent_id: Option<&str>, position: i32) -> Channel {
        serde_json::from_value(json!({
            "id": id,
            "type": channel_type,
            "spaceId": "1",
            "parentId": parent_id,
            "position": position,
        }))
        .unwrap()
    }

    fn state() -> ClientState {
        let mut state = ClientState::default();
        for channel in [
            channel("10", CATEGORY, None, 0),
            channel("11", TEXT, Some("10"), 1),
            channel("12", TEXT, Some("10"), 2),
            channel("20", TEXT, None, 3),
        ] {
            state.channels.insert(channel.id.clone(), channel);
        }
        state
    }

    #[test]
    fn a_channel_follows_its_own_row_then_its_category() {
        let follows = vec![
            ChannelFollow {
                channel_id: "10".into(),
                followed: true,
            },
            ChannelFollow {
                channel_id: "12".into(),
                followed: false,
            },
        ];
        assert!(is_channel_followed(&follows, "11", Some("10")));
        assert!(!is_channel_followed(&follows, "12", Some("10")));
        assert!(!is_channel_followed(&follows, "20", None));
    }

    #[test]
    fn nothing_is_hidden_while_show_all_is_on() {
        let state = state();
        assert!(!state.is_channel_hidden_by_follows("1", "11"));
        assert_eq!(
            state
                .channel_list_channels("1", &HashSet::new(), None)
                .len(),
            4
        );
    }

    #[test]
    fn unfollowing_with_show_all_on_seeds_everything_else() {
        let mut state = state();
        let patch = state.channel_follow_patch("1", "20", false);
        assert_eq!(patch.hide_unfollowed, Some(true));
        state.apply_channel_follows_patch("1", &patch);
        assert!(state.is_channel_hidden_by_follows("1", "20"));
        assert!(!state.is_channel_hidden_by_follows("1", "11"));
        let listed: Vec<&str> = state
            .channel_list_channels("1", &HashSet::new(), None)
            .into_iter()
            .map(|channel| channel.id.as_str())
            .collect();
        assert_eq!(listed, vec!["10", "11", "12"]);
    }

    #[test]
    fn the_previewed_channel_stays_in_the_list() {
        let mut state = state();
        state.apply_channel_follows_patch("1", &state.channel_follow_patch("1", "20", false));
        let listed = state.channel_list_channels("1", &HashSet::new(), Some("20"));
        assert!(listed.iter().any(|channel| channel.id == "20"));
    }

    #[test]
    fn following_a_category_clears_its_channels_own_rows() {
        let mut state = state();
        state.apply_channel_follows_patch("1", &state.channel_follow_patch("1", "12", false));
        let patch = state.channel_follow_patch("1", "10", true);
        assert_eq!(patch.hide_unfollowed, None);
        assert!(patch.changes.contains(&FollowChange {
            channel_id: "12".into(),
            followed: None
        }));
        state.apply_channel_follows_patch("1", &patch);
        assert!(state.is_channel_followed("1", "12"));
    }

    #[test]
    fn an_unfollowed_category_hides_with_its_channels() {
        let mut state = state();
        state.apply_channel_follows_patch("1", &state.channel_follow_patch("1", "10", false));
        let listed: Vec<&str> = state
            .channel_list_channels("1", &HashSet::new(), None)
            .into_iter()
            .map(|channel| channel.id.as_str())
            .collect();
        assert_eq!(listed, vec!["20"]);
    }

    #[test]
    fn the_patch_body_matches_the_rest_route() {
        let patch = FollowsPatch {
            hide_unfollowed: Some(false),
            changes: vec![FollowChange {
                channel_id: "5".into(),
                followed: None,
            }],
        };
        assert_eq!(
            patch.to_body(),
            json!({ "hideUnfollowed": false, "follows": [{ "channelId": "5", "followed": null }] })
        );
    }
}
