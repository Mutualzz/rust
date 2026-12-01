use std::collections::{HashMap, HashSet};

use mutualzz_protocol::User;
use serde::Deserialize;

pub const MAX_LINKS_PER_RESOLVE: usize = 25;

#[derive(Debug, Clone, Deserialize)]
pub struct ResolvedPost {
    pub id: String,
    #[serde(default)]
    pub author: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolvedLinks {
    pub posts: Vec<ResolvedPost>,
    pub users: Vec<User>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkBatch {
    pub post_ids: Vec<String>,
    pub usernames: Vec<String>,
}

impl LinkBatch {
    pub fn is_empty(&self) -> bool {
        self.post_ids.is_empty() && self.usernames.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct LinkResolver {
    post_authors: HashMap<String, String>,
    requested_posts: HashSet<String>,
    requested_users: HashSet<String>,
    queued: LinkBatch,
}

fn drain_front(queue: &mut Vec<String>) -> Vec<String> {
    let count = queue.len().min(MAX_LINKS_PER_RESOLVE);
    queue.drain(..count).collect()
}

impl LinkResolver {
    pub fn request_post(&mut self, post_id: &str) -> bool {
        if !self.requested_posts.insert(post_id.to_owned()) {
            return false;
        }
        self.queued.post_ids.push(post_id.to_owned());
        true
    }

    pub fn request_user(&mut self, identifier: &str) -> bool {
        let normalized = identifier.to_lowercase();
        if !self.requested_users.insert(normalized.clone()) {
            return false;
        }
        self.queued.usernames.push(normalized);
        true
    }

    pub fn take_batch(&mut self) -> LinkBatch {
        LinkBatch {
            post_ids: drain_front(&mut self.queued.post_ids),
            usernames: drain_front(&mut self.queued.usernames),
        }
    }

    pub fn has_queued(&self) -> bool {
        !self.queued.is_empty()
    }

    pub fn allow_retry(&mut self, batch: &LinkBatch) {
        for post_id in &batch.post_ids {
            self.requested_posts.remove(post_id);
        }
        for username in &batch.usernames {
            self.requested_users.remove(username);
        }
    }

    pub fn set_post_author(&mut self, post_id: String, author_id: String) {
        self.post_authors.insert(post_id, author_id);
    }

    pub fn post_author_id(&self, post_id: &str) -> Option<&str> {
        self.post_authors.get(post_id).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_requested_once_in_batches_until_they_fail() {
        let mut resolver = LinkResolver::default();
        assert!(resolver.request_user("Someone"));
        assert!(!resolver.request_user("someone"));
        for index in 0..30 {
            assert!(resolver.request_post(&index.to_string()));
        }
        let first = resolver.take_batch();
        assert_eq!(first.usernames, vec!["someone"]);
        assert_eq!(first.post_ids.len(), MAX_LINKS_PER_RESOLVE);
        assert!(resolver.has_queued());
        assert_eq!(resolver.take_batch().post_ids.len(), 5);
        assert!(!resolver.has_queued());
        resolver.allow_retry(&first);
        assert!(resolver.request_user("someone"));
    }
}
