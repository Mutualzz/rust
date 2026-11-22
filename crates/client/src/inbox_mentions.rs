use std::collections::HashMap;

use mutualzz_protocol::Message;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MentionFilters {
    pub include_everyone: bool,
    pub include_roles: bool,
    pub all_spaces: bool,
}

impl Default for MentionFilters {
    fn default() -> Self {
        Self {
            include_everyone: true,
            include_roles: true,
            all_spaces: true,
        }
    }
}

impl MentionFilters {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MentionsKey {
    pub include_everyone: bool,
    pub include_roles: bool,
    pub space_id: Option<String>,
}

impl MentionsKey {
    pub fn new(filters: &MentionFilters, active_space_id: Option<&str>) -> Self {
        Self {
            include_everyone: filters.include_everyone,
            include_roles: filters.include_roles,
            space_id: active_space_id
                .filter(|_| !filters.all_spaces)
                .map(str::to_owned),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentionKind {
    User,
    Role,
    Everyone,
}

pub fn mention_kind_for(
    message: &Message,
    account_id: &str,
    own_role_ids: &[String],
) -> Option<MentionKind> {
    let mentions = &message.mentions;
    if mentions
        .iter()
        .any(|mention| mention.mention_type == "user" && mention.id.as_deref() == Some(account_id))
    {
        return Some(MentionKind::User);
    }
    if mentions.iter().any(|mention| {
        mention.mention_type == "role"
            && mention
                .id
                .as_ref()
                .is_some_and(|role_id| own_role_ids.contains(role_id))
    }) {
        return Some(MentionKind::Role);
    }
    if mentions
        .iter()
        .any(|mention| mention.mention_type == "everyone")
    {
        return Some(MentionKind::Everyone);
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct MentionsPage {
    pub messages: Vec<Message>,
    pub has_more: bool,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MentionsFeed {
    pub pages: Vec<MentionsPage>,
    pub loading: bool,
    pub fetching_next: bool,
}

impl MentionsFeed {
    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.pages.iter().flat_map(|page| page.messages.iter())
    }

    pub fn is_loading(&self) -> bool {
        self.pages.is_empty()
    }

    pub fn next_before(&self) -> Option<&str> {
        self.pages
            .last()
            .filter(|page| page.has_more)
            .and_then(|page| page.next_before.as_deref())
    }
}

#[derive(Debug, Clone, Default)]
pub struct MentionsCache {
    feeds: HashMap<MentionsKey, MentionsFeed>,
}

impl MentionsCache {
    pub fn feed(&self, key: &MentionsKey) -> Option<&MentionsFeed> {
        self.feeds.get(key)
    }

    pub fn begin_first_page(&mut self, key: &MentionsKey) -> bool {
        let feed = self.feeds.entry(key.clone()).or_default();
        if feed.loading || !feed.pages.is_empty() {
            return false;
        }
        feed.loading = true;
        true
    }

    pub fn begin_next_page(&mut self, key: &MentionsKey) -> Option<String> {
        let feed = self.feeds.get_mut(key)?;
        if feed.fetching_next || feed.loading {
            return None;
        }
        let before = feed.next_before()?.to_owned();
        feed.fetching_next = true;
        Some(before)
    }

    pub fn finish_page(&mut self, key: &MentionsKey, page: Option<MentionsPage>) {
        let feed = self.feeds.entry(key.clone()).or_default();
        feed.loading = false;
        feed.fetching_next = false;
        if let Some(page) = page {
            feed.pages.push(page);
        }
    }

    pub fn remove(&mut self, message_id: &str) {
        for feed in self.feeds.values_mut() {
            for page in &mut feed.pages {
                page.messages.retain(|message| message.id != message_id);
            }
        }
    }

    pub fn insert(&mut self, message: &Message, kind: MentionKind, space_id: Option<&str>) {
        for (key, feed) in &mut self.feeds {
            if feed.pages.is_empty() {
                continue;
            }
            if kind == MentionKind::Everyone && !key.include_everyone {
                continue;
            }
            if kind == MentionKind::Role && !key.include_roles {
                continue;
            }
            if key.space_id.is_some() && key.space_id.as_deref() != space_id {
                continue;
            }
            if feed.messages().any(|existing| existing.id == message.id) {
                continue;
            }
            feed.pages[0].messages.insert(0, message.clone());
        }
    }

    pub fn clear_all(&mut self) {
        for feed in self.feeds.values_mut() {
            if feed.pages.is_empty() {
                continue;
            }
            feed.pages = vec![MentionsPage::default()];
            feed.fetching_next = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: &str, mentions: serde_json::Value) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "channelId": "100",
            "createdAt": "2026-11-19T12:00:00Z",
            "edited": false,
            "mentions": mentions,
        }))
        .unwrap()
    }

    #[test]
    fn mention_kind_prefers_user_then_role_then_everyone() {
        let roles = vec!["7".to_owned()];
        let user = message(
            "1",
            serde_json::json!([{ "type": "everyone" }, { "type": "user", "id": "me" }]),
        );
        let role = message("2", serde_json::json!([{ "type": "role", "id": "7" }]));
        let other_role = message("3", serde_json::json!([{ "type": "role", "id": "8" }]));
        let everyone = message("4", serde_json::json!([{ "type": "everyone" }]));
        assert_eq!(
            mention_kind_for(&user, "me", &roles),
            Some(MentionKind::User)
        );
        assert_eq!(
            mention_kind_for(&role, "me", &roles),
            Some(MentionKind::Role)
        );
        assert_eq!(mention_kind_for(&other_role, "me", &roles), None);
        assert_eq!(
            mention_kind_for(&everyone, "me", &roles),
            Some(MentionKind::Everyone)
        );
    }

    #[test]
    fn cache_pages_insert_remove_and_clear_like_the_query_cache() {
        let mut cache = MentionsCache::default();
        let all = MentionsKey::new(&MentionFilters::default(), Some("50"));
        let no_everyone = MentionsKey::new(
            &MentionFilters {
                include_everyone: false,
                all_spaces: false,
                ..MentionFilters::default()
            },
            Some("50"),
        );
        assert_eq!(all.space_id, None);
        assert_eq!(no_everyone.space_id.as_deref(), Some("50"));
        assert!(cache.begin_first_page(&all));
        assert!(!cache.begin_first_page(&all));
        cache.finish_page(
            &all,
            Some(MentionsPage {
                messages: vec![message("10", serde_json::json!([]))],
                has_more: true,
                next_before: Some("10".to_owned()),
            }),
        );
        assert!(cache.begin_first_page(&no_everyone));
        cache.finish_page(&no_everyone, Some(MentionsPage::default()));
        assert_eq!(cache.begin_next_page(&all).as_deref(), Some("10"));
        assert_eq!(cache.begin_next_page(&all), None);
        cache.finish_page(&all, None);

        cache.insert(
            &message("11", serde_json::json!([])),
            MentionKind::Everyone,
            Some("50"),
        );
        assert_eq!(cache.feed(&all).unwrap().messages().count(), 2);
        assert_eq!(cache.feed(&no_everyone).unwrap().messages().count(), 0);
        cache.insert(
            &message("12", serde_json::json!([])),
            MentionKind::User,
            Some("60"),
        );
        assert_eq!(cache.feed(&no_everyone).unwrap().messages().count(), 0);
        cache.insert(
            &message("13", serde_json::json!([])),
            MentionKind::User,
            Some("50"),
        );
        assert_eq!(
            cache
                .feed(&no_everyone)
                .unwrap()
                .messages()
                .next()
                .map(|message| message.id.as_str()),
            Some("13")
        );

        cache.remove("11");
        assert_eq!(cache.feed(&all).unwrap().messages().count(), 3);
        cache.clear_all();
        assert_eq!(cache.feed(&all).unwrap().messages().count(), 0);
        assert!(!cache.feed(&all).unwrap().is_loading());
        assert_eq!(cache.feed(&all).unwrap().next_before(), None);
    }
}
