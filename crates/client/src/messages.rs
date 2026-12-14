use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use anyhow::Result;
use mutualzz_protocol::{
    MESSAGE_TYPE_DEFAULT, MESSAGE_TYPE_REPLY, Message, MessageDeletePayload,
    MessageReactionAddPayload, MessageReactionRemoveAllPayload, MessageReactionRemoveEmojiPayload,
    MessageReactionRemovePayload, ReactionEmoji,
};
use serde::Deserialize;
use serde_json::Value;

pub enum MessageEvent {
    Created(Message),
    Updated(Message),
    Deleted(MessageDeletePayload),
    ReactionAdd(MessageReactionAddPayload),
    ReactionRemove(MessageReactionRemovePayload),
    ReactionRemoveEmoji(MessageReactionRemoveEmojiPayload),
    ReactionRemoveAll(MessageReactionRemoveAllPayload),
}

impl MessageEvent {
    pub fn parse(name: &str, data: &Value) -> Result<Option<Self>> {
        let event = match name {
            "MESSAGE_CREATE" => Self::Created(Message::deserialize(data)?),
            "MESSAGE_UPDATE" => Self::Updated(Message::deserialize(data)?),
            "MESSAGE_DELETE" => Self::Deleted(MessageDeletePayload::deserialize(data)?),
            "MESSAGE_REACTION_ADD" => {
                Self::ReactionAdd(MessageReactionAddPayload::deserialize(data)?)
            }
            "MESSAGE_REACTION_REMOVE" => {
                Self::ReactionRemove(MessageReactionRemovePayload::deserialize(data)?)
            }
            "MESSAGE_REACTION_REMOVE_EMOJI" => {
                Self::ReactionRemoveEmoji(MessageReactionRemoveEmojiPayload::deserialize(data)?)
            }
            "MESSAGE_REACTION_REMOVE_ALL" => {
                Self::ReactionRemoveAll(MessageReactionRemoveAllPayload::deserialize(data)?)
            }
            _ => return Ok(None),
        };
        Ok(Some(event))
    }

    pub fn channel_id(&self) -> &str {
        match self {
            Self::Created(message) | Self::Updated(message) => &message.channel_id,
            Self::Deleted(payload) => &payload.channel_id,
            Self::ReactionAdd(payload) => &payload.channel_id,
            Self::ReactionRemove(payload) => &payload.channel_id,
            Self::ReactionRemoveEmoji(payload) => &payload.channel_id,
            Self::ReactionRemoveAll(payload) => &payload.channel_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageChange {
    Inserted(usize),
    Updated(usize),
    Removed(usize),
}

pub const HISTORY_PAGE_SIZE: usize = 50;
pub const MAX_MESSAGE_LENGTH: usize = 2000;

fn snowflake_order(first: &str, second: &str) -> Ordering {
    first
        .len()
        .cmp(&second.len())
        .then_with(|| first.cmp(second))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueuedMessageStatus {
    Sending,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAttachment {
    pub name: String,
    pub size: u64,
    pub content_type: String,
    pub preview_path: Option<std::path::PathBuf>,
    pub preview_size: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Default)]
struct QueuedUpload {
    attachments: Vec<PendingAttachment>,
    progress: u8,
}

pub struct ChannelMessages {
    channel_id: String,
    messages: Vec<Message>,
    queued: HashMap<String, QueuedMessageStatus>,
    queued_uploads: HashMap<String, QueuedUpload>,
    has_more_history: bool,
    expanded_blocked_ids: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockedRun {
    pub start: usize,
    pub count: usize,
    pub is_expanded: bool,
}

impl BlockedRun {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.count
    }

    pub fn hides(&self, index: usize) -> bool {
        !self.is_expanded && self.range().contains(&index)
    }
}

fn is_hidden_by_block(message: &Message, blocked_user_ids: &HashSet<String>) -> bool {
    matches!(
        message.message_type,
        MESSAGE_TYPE_DEFAULT | MESSAGE_TYPE_REPLY
    ) && message
        .author_id
        .as_ref()
        .is_some_and(|author_id| blocked_user_ids.contains(author_id))
}

fn is_same_day(first: &Message, second: &Message) -> bool {
    let local_day = |message: &Message| {
        chrono::DateTime::parse_from_rfc3339(&message.created_at)
            .ok()
            .map(|time| time.with_timezone(&chrono::Local).date_naive())
    };
    local_day(first) == local_day(second)
}

impl ChannelMessages {
    pub fn new(channel_id: String) -> Self {
        Self {
            channel_id,
            messages: Vec::new(),
            queued: HashMap::new(),
            queued_uploads: HashMap::new(),
            has_more_history: false,
            expanded_blocked_ids: HashSet::new(),
        }
    }

    pub fn blocked_run(
        &self,
        index: usize,
        blocked_user_ids: &HashSet<String>,
    ) -> Option<BlockedRun> {
        let message = self.messages.get(index)?;
        if blocked_user_ids.is_empty() || !is_hidden_by_block(message, blocked_user_ids) {
            return None;
        }
        let belongs = |candidate: &&Message| {
            is_hidden_by_block(candidate, blocked_user_ids) && is_same_day(candidate, message)
        };
        let before = self.messages[..index]
            .iter()
            .rev()
            .take_while(belongs)
            .count();
        let after = self.messages[index..].iter().take_while(belongs).count();
        let start = index - before;
        let count = before + after;
        let is_expanded = self.messages[start..start + count]
            .iter()
            .any(|message| self.expanded_blocked_ids.contains(&message.id));
        Some(BlockedRun {
            start,
            count,
            is_expanded,
        })
    }

    pub fn toggle_blocked(
        &mut self,
        first_message_id: &str,
        blocked_user_ids: &HashSet<String>,
    ) -> Option<BlockedRun> {
        let index = self.message_index(first_message_id)?;
        let mut run = self.blocked_run(index, blocked_user_ids)?;
        if run.is_expanded {
            for message in &self.messages[run.range()] {
                self.expanded_blocked_ids.remove(&message.id);
            }
        } else {
            self.expand_blocked(first_message_id);
        }
        run.is_expanded = !run.is_expanded;
        Some(run)
    }

    pub fn expand_blocked(&mut self, message_id: &str) {
        self.expanded_blocked_ids.insert(message_id.to_owned());
    }

    pub fn channel_id(&self) -> &str {
        &self.channel_id
    }

    pub fn has_more_history(&self) -> bool {
        self.has_more_history
    }

    pub fn oldest_message_id(&self) -> Option<&str> {
        self.messages.first().map(|message| message.id.as_str())
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn author_ids(&self) -> Vec<String> {
        self.messages
            .iter()
            .filter_map(|message| {
                message
                    .author_id
                    .clone()
                    .or_else(|| message.author.as_ref().map(|author| author.id.clone()))
            })
            .collect()
    }

    pub fn message_index(&self, message_id: &str) -> Option<usize> {
        self.position(message_id)
    }

    pub fn queued_status(&self, message_id: &str) -> Option<&QueuedMessageStatus> {
        self.queued.get(message_id)
    }

    pub fn enqueue(&mut self, message: Message) -> MessageChange {
        self.queued
            .insert(message.id.clone(), QueuedMessageStatus::Sending);
        self.messages.push(message);
        MessageChange::Inserted(self.messages.len() - 1)
    }

    pub fn set_pending_attachments(&mut self, nonce: &str, attachments: Vec<PendingAttachment>) {
        if attachments.is_empty() || !self.queued.contains_key(nonce) {
            return;
        }
        self.queued_uploads.insert(
            nonce.to_owned(),
            QueuedUpload {
                attachments,
                progress: 0,
            },
        );
    }

    pub fn pending_attachments(&self, message_id: &str) -> &[PendingAttachment] {
        self.queued_uploads
            .get(message_id)
            .map(|upload| upload.attachments.as_slice())
            .unwrap_or_default()
    }

    pub fn queued_progress(&self, message_id: &str) -> u8 {
        self.queued_uploads
            .get(message_id)
            .map(|upload| upload.progress)
            .unwrap_or_default()
    }

    pub fn set_queued_progress(&mut self, nonce: &str, progress: u8) -> Option<MessageChange> {
        let upload = self.queued_uploads.get_mut(nonce)?;
        if upload.progress == progress {
            return None;
        }
        upload.progress = progress;
        self.position(nonce).map(MessageChange::Updated)
    }

    pub fn fail_queued(&mut self, nonce: &str, error: String) -> Option<MessageChange> {
        let status = self.queued.get_mut(nonce)?;
        *status = QueuedMessageStatus::Failed(error);
        self.position(nonce).map(MessageChange::Updated)
    }

    pub fn remove_queued(&mut self, nonce: &str) -> Option<MessageChange> {
        self.queued.remove(nonce)?;
        self.queued_uploads.remove(nonce);
        let index = self.position(nonce)?;
        self.messages.remove(index);
        Some(MessageChange::Removed(index))
    }

    pub fn load_history(&mut self, history: Vec<Message>) {
        self.has_more_history = history.len() >= HISTORY_PAGE_SIZE;
        let live_messages = std::mem::take(&mut self.messages);
        self.messages = history;
        for message in live_messages {
            if !self.contains(&message.id) {
                self.messages.push(message);
            }
        }
    }

    pub fn merge_latest(&mut self, page: Vec<Message>, fetch_started: &str) {
        let page_is_complete = page.len() < HISTORY_PAGE_SIZE;
        let page_ids: HashSet<String> = page.iter().map(|message| message.id.clone()).collect();
        let oldest = page.first().map(|message| message.id.clone());
        let mut older = Vec::new();
        let mut newer = Vec::new();
        let mut queued = Vec::new();
        for message in std::mem::take(&mut self.messages) {
            if self.queued.contains_key(&message.id) {
                queued.push(message);
                continue;
            }
            if page_ids.contains(&message.id) {
                continue;
            }
            let is_older = oldest
                .as_deref()
                .is_some_and(|oldest| snowflake_order(&message.id, oldest) == Ordering::Less);
            let is_newer = snowflake_order(&message.id, fetch_started) == Ordering::Greater;
            if is_older && !page_is_complete {
                older.push(message);
            } else if is_newer {
                newer.push(message);
            }
        }
        self.has_more_history = if older.is_empty() {
            !page_is_complete
        } else {
            self.has_more_history
        };
        self.messages = older;
        self.messages.extend(page);
        self.messages.extend(newer);
        self.messages.extend(queued);
    }

    pub fn prune(&mut self, retained: usize) {
        self.expanded_blocked_ids.clear();
        if self.messages.len() <= retained {
            return;
        }
        let removed = self.messages.len() - retained;
        self.messages.drain(..removed);
        self.has_more_history = true;
    }

    pub fn prepend_history(&mut self, older: Vec<Message>) -> usize {
        self.has_more_history = older.len() >= HISTORY_PAGE_SIZE;
        let new_messages: Vec<Message> = older
            .into_iter()
            .filter(|message| !self.contains(&message.id))
            .collect();
        let inserted_count = new_messages.len();
        self.messages.splice(0..0, new_messages);
        inserted_count
    }

    pub fn apply(
        &mut self,
        event: MessageEvent,
        current_user_id: Option<&str>,
    ) -> Option<MessageChange> {
        if event.channel_id() != self.channel_id {
            return None;
        }
        match event {
            MessageEvent::Created(message) => {
                let queued_nonce = message
                    .nonce
                    .clone()
                    .filter(|nonce| self.queued.contains_key(nonce));
                if let Some(nonce) = queued_nonce {
                    if self.contains(&message.id) {
                        return self.remove_queued(&nonce);
                    }
                    self.queued.remove(&nonce);
                    self.queued_uploads.remove(&nonce);
                    let index = self.position(&nonce)?;
                    self.messages[index] = message;
                    return Some(MessageChange::Updated(index));
                }
                if self.contains(&message.id) {
                    return None;
                }
                self.messages.push(message);
                Some(MessageChange::Inserted(self.messages.len() - 1))
            }
            MessageEvent::Updated(mut message) => {
                let index = self.position(&message.id)?;
                let existing = &mut self.messages[index];
                if message.author.is_none() {
                    message.author = existing.author.take();
                }
                if message.reactions.is_empty() {
                    message.reactions = existing.reactions.clone();
                }
                if message.member.is_none() {
                    message.member = existing.member.take();
                }
                if message.embeds.is_none() {
                    message.embeds = existing.embeds.take();
                }
                if message.thread.is_none() {
                    message.thread = existing.thread.take();
                }
                *existing = message;
                Some(MessageChange::Updated(index))
            }
            MessageEvent::Deleted(payload) => {
                let index = self.position(&payload.id)?;
                self.messages.remove(index);
                Some(MessageChange::Removed(index))
            }
            MessageEvent::ReactionAdd(payload) => {
                let is_me = current_user_id == Some(payload.user_id.as_str());
                let index = self.position(&payload.message_id)?;
                let message = &mut self.messages[index];
                if let Some(reaction) = message
                    .reactions
                    .iter_mut()
                    .find(|reaction| reaction_emojis_match(&reaction.emoji, &payload.emoji))
                {
                    if is_me && reaction.me {
                        return None;
                    }
                    reaction.count += 1;
                    if is_me {
                        reaction.me = true;
                    }
                } else {
                    message.reactions.push(mutualzz_protocol::MessageReaction {
                        emoji: payload.emoji,
                        count: 1,
                        me: is_me,
                    });
                }
                Some(MessageChange::Updated(index))
            }
            MessageEvent::ReactionRemove(payload) => {
                let is_me = current_user_id == Some(payload.user_id.as_str());
                let index = self.position(&payload.message_id)?;
                let message = &mut self.messages[index];
                let reaction_index = message
                    .reactions
                    .iter()
                    .position(|reaction| reaction_emojis_match(&reaction.emoji, &payload.emoji))?;
                let reaction = &mut message.reactions[reaction_index];
                if is_me && !reaction.me {
                    return None;
                }
                if reaction.count <= 1 {
                    message.reactions.remove(reaction_index);
                } else {
                    reaction.count -= 1;
                    if is_me {
                        reaction.me = false;
                    }
                }
                Some(MessageChange::Updated(index))
            }
            MessageEvent::ReactionRemoveEmoji(payload) => {
                let index = self.position(&payload.message_id)?;
                let message = &mut self.messages[index];
                let removed = message
                    .reactions
                    .iter()
                    .position(|reaction| reaction_emojis_match(&reaction.emoji, &payload.emoji))?;
                message.reactions.remove(removed);
                Some(MessageChange::Updated(index))
            }
            MessageEvent::ReactionRemoveAll(payload) => {
                let index = self.position(&payload.message_id)?;
                self.messages[index].reactions.clear();
                Some(MessageChange::Updated(index))
            }
        }
    }

    pub fn toggle_reaction(&mut self, message_id: &str, emoji: &ReactionEmoji) -> Option<bool> {
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)?;
        if let Some(reaction_index) = message
            .reactions
            .iter()
            .position(|reaction| reaction_emojis_match(&reaction.emoji, emoji))
        {
            if message.reactions[reaction_index].me {
                message.reactions[reaction_index].me = false;
                message.reactions[reaction_index].count =
                    message.reactions[reaction_index].count.saturating_sub(1);
                if message.reactions[reaction_index].count == 0 {
                    message.reactions.remove(reaction_index);
                }
                Some(false)
            } else {
                message.reactions[reaction_index].me = true;
                message.reactions[reaction_index].count += 1;
                Some(true)
            }
        } else {
            message.reactions.push(mutualzz_protocol::MessageReaction {
                emoji: emoji.clone(),
                count: 1,
                me: true,
            });
            Some(true)
        }
    }

    pub fn replace_reactions(
        &mut self,
        message_id: &str,
        reactions: Vec<mutualzz_protocol::MessageReaction>,
    ) -> bool {
        let Some(message) = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
        else {
            return false;
        };
        message.reactions = reactions;
        true
    }

    fn position(&self, message_id: &str) -> Option<usize> {
        self.messages
            .iter()
            .position(|message| message.id == message_id)
    }

    fn contains(&self, message_id: &str) -> bool {
        self.position(message_id).is_some()
    }
}

pub fn reaction_emojis_match(left: &ReactionEmoji, right: &ReactionEmoji) -> bool {
    match (left, right) {
        (ReactionEmoji::Unicode { value: left }, ReactionEmoji::Unicode { value: right }) => {
            left == right
        }
        (
            ReactionEmoji::Expression { expression: left },
            ReactionEmoji::Expression { expression: right },
        ) => left.id == right.id,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(id: &str, channel_id: &str, content: &str) -> Message {
        Message::deserialize(&json!({
            "id": id,
            "channelId": channel_id,
            "content": content,
            "createdAt": "2026-11-15T12:00:00.000+00:00",
            "authorId": "1",
            "author": { "id": "1", "username": "tester" },
            "edited": false,
        }))
        .unwrap()
    }

    fn message_from(id: &str, author_id: &str, created_at: &str) -> Message {
        let mut message = message(id, "100", "hi");
        message.author_id = Some(author_id.to_owned());
        message.created_at = created_at.to_owned();
        message
    }

    #[test]
    fn blocked_messages_collapse_into_runs_per_day() {
        let first_day = "2026-11-15T12:00:00.000+00:00";
        let second_day = "2026-11-17T12:00:00.000+00:00";
        let mut channel = ChannelMessages::new("100".to_owned());
        channel.load_history(vec![
            message_from("1", "1", first_day),
            message_from("2", "9", first_day),
            message_from("3", "8", first_day),
            message_from("4", "9", second_day),
            message_from("5", "1", second_day),
        ]);
        let blocked = HashSet::from(["8".to_owned(), "9".to_owned()]);
        let run = |channel: &ChannelMessages, index: usize| channel.blocked_run(index, &blocked);

        assert_eq!(channel.blocked_run(1, &HashSet::new()), None);
        assert_eq!(run(&channel, 0), None);
        assert_eq!(run(&channel, 4), None);
        let collapsed = BlockedRun {
            start: 1,
            count: 2,
            is_expanded: false,
        };
        assert_eq!(run(&channel, 1), Some(collapsed));
        assert_eq!(run(&channel, 2), Some(collapsed));
        assert_eq!(
            run(&channel, 3).map(|run| (run.start, run.count)),
            Some((3, 1))
        );
        assert!(collapsed.hides(2));

        let toggled = channel.toggle_blocked("2", &blocked).unwrap();
        assert!(toggled.is_expanded);
        assert!(!run(&channel, 2).unwrap().hides(2));
        assert!(!channel.toggle_blocked("2", &blocked).unwrap().is_expanded);

        channel.expand_blocked("3");
        assert!(run(&channel, 1).unwrap().is_expanded);
        channel.prune(5);
        assert!(!run(&channel, 1).unwrap().is_expanded);

        let mut system = message_from("6", "9", second_day);
        system.message_type = 99;
        channel.load_history(vec![system]);
        assert_eq!(run(&channel, 0), None);
    }

    #[test]
    fn queued_messages_are_replaced_by_the_confirmed_message() {
        let mut messages = ChannelMessages::new("100".to_owned());
        let mut queued = message("nonce-1", "100", "hi");
        queued.nonce = None;
        assert_eq!(messages.enqueue(queued), MessageChange::Inserted(0));
        assert_eq!(
            messages.queued_status("nonce-1"),
            Some(&QueuedMessageStatus::Sending)
        );

        let mut confirmed = message("900", "100", "hi");
        confirmed.nonce = Some("nonce-1".to_owned());
        assert_eq!(
            messages.apply(MessageEvent::Created(confirmed.clone()), None),
            Some(MessageChange::Updated(0))
        );
        assert_eq!(messages.messages()[0].id, "900");
        assert_eq!(messages.queued_status("nonce-1"), None);
        assert_eq!(messages.apply(MessageEvent::Created(confirmed), None), None);
    }

    fn pending_file(name: &str) -> PendingAttachment {
        PendingAttachment {
            name: name.to_owned(),
            size: 2048,
            content_type: "text/plain".to_owned(),
            preview_path: None,
            preview_size: None,
        }
    }

    #[test]
    fn pending_attachments_follow_the_queued_message() {
        let mut messages = ChannelMessages::new("100".to_owned());
        messages.set_pending_attachments("nonce-3", vec![pending_file("early.txt")]);
        assert!(messages.pending_attachments("nonce-3").is_empty());

        messages.enqueue(message("nonce-3", "100", ""));
        messages.set_pending_attachments("nonce-3", vec![pending_file("notes.txt")]);
        assert_eq!(messages.pending_attachments("nonce-3")[0].name, "notes.txt");
        assert_eq!(messages.queued_progress("nonce-3"), 0);
        assert_eq!(
            messages.set_queued_progress("nonce-3", 40),
            Some(MessageChange::Updated(0))
        );
        assert_eq!(messages.set_queued_progress("nonce-3", 40), None);
        assert_eq!(messages.queued_progress("nonce-3"), 40);

        messages.fail_queued("nonce-3", "nope".to_owned());
        assert_eq!(messages.pending_attachments("nonce-3").len(), 1);

        messages.enqueue(message("nonce-4", "100", ""));
        messages.set_pending_attachments("nonce-4", vec![pending_file("other.txt")]);
        messages.remove_queued("nonce-3");
        assert!(messages.pending_attachments("nonce-3").is_empty());

        let mut confirmed_other = message("902", "100", "");
        confirmed_other.nonce = Some("nonce-4".to_owned());
        messages.apply(MessageEvent::Created(confirmed_other), None);
        assert!(messages.pending_attachments("nonce-4").is_empty());
        assert_eq!(messages.queued_progress("nonce-4"), 0);
    }

    #[test]
    fn failed_messages_keep_their_error_until_removed() {
        let mut messages = ChannelMessages::new("100".to_owned());
        messages.enqueue(message("nonce-2", "100", "hi"));
        assert_eq!(
            messages.fail_queued("nonce-2", "nope".to_owned()),
            Some(MessageChange::Updated(0))
        );
        assert_eq!(
            messages.queued_status("nonce-2"),
            Some(&QueuedMessageStatus::Failed("nope".to_owned()))
        );
        assert_eq!(
            messages.remove_queued("nonce-2"),
            Some(MessageChange::Removed(0))
        );
        assert!(messages.messages().is_empty());
    }

    #[test]
    fn keeps_live_messages_that_arrive_before_history() {
        let mut channel = ChannelMessages::new("10".to_owned());
        assert_eq!(
            channel.apply(MessageEvent::Created(message("3", "10", "live")), None),
            Some(MessageChange::Inserted(0))
        );

        channel.load_history(vec![message("1", "10", "old"), message("2", "10", "older")]);

        let ids: Vec<&str> = channel
            .messages()
            .iter()
            .map(|message| message.id.as_str())
            .collect();
        assert_eq!(ids, ["1", "2", "3"]);
    }

    fn ids(channel: &ChannelMessages) -> Vec<&str> {
        channel
            .messages()
            .iter()
            .map(|message| message.id.as_str())
            .collect()
    }

    fn page(range: std::ops::RangeInclusive<u32>) -> Vec<Message> {
        range
            .map(|id| message(&(1000 + id).to_string(), "10", "page"))
            .collect()
    }

    #[test]
    fn merging_the_latest_page_keeps_older_pages_and_drops_deleted_messages() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(page(1..=50));
        channel.prepend_history(vec![message("999", "10", "oldest")]);
        let mut latest = page(3..=52);
        latest.retain(|message| message.id != "1010");
        latest.push(message("1053", "10", "new"));
        channel.merge_latest(latest, "1052");
        let merged = ids(&channel);
        assert_eq!(merged.first(), Some(&"999"));
        assert!(merged.contains(&"1001") && merged.contains(&"1002"));
        assert!(!merged.contains(&"1010"));
        assert_eq!(merged.last(), Some(&"1053"));
    }

    #[test]
    fn a_short_latest_page_is_the_whole_history() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(page(1..=50));
        channel.merge_latest(page(40..=45), "1050");
        assert_eq!(ids(&channel).len(), 6);
        assert!(!channel.has_more_history());
    }

    #[test]
    fn messages_created_after_the_fetch_started_survive_the_merge() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(page(1..=5));
        channel.apply(MessageEvent::Created(message("1007", "10", "raced")), None);
        channel.merge_latest(page(1..=5), "1006");
        assert_eq!(ids(&channel).last(), Some(&"1007"));
    }

    #[test]
    fn pruning_keeps_the_newest_messages() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(page(1..=30));
        channel.prune(10);
        assert_eq!(ids(&channel).first(), Some(&"1021"));
        assert_eq!(ids(&channel).len(), 10);
        assert!(channel.has_more_history());
    }

    #[test]
    fn ignores_events_for_other_channels_and_duplicates() {
        let mut channel = ChannelMessages::new("10".to_owned());
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "99", "elsewhere")), None),
            None
        );
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "10", "here")), None),
            Some(MessageChange::Inserted(0))
        );
        assert_eq!(
            channel.apply(MessageEvent::Created(message("1", "10", "here")), None),
            None
        );
        assert_eq!(channel.messages().len(), 1);
    }

    #[test]
    fn update_keeps_author_when_payload_has_none() {
        let mut channel = ChannelMessages::new("10".to_owned());
        let mut original = message("1", "10", "before");
        original.reactions.push(mutualzz_protocol::MessageReaction {
            emoji: ReactionEmoji::Unicode {
                value: "👍".to_owned(),
            },
            count: 1,
            me: true,
        });
        channel.load_history(vec![original]);

        let mut edited = message("1", "10", "after");
        edited.author = None;
        assert_eq!(
            channel.apply(MessageEvent::Updated(edited), None),
            Some(MessageChange::Updated(0))
        );

        let updated = &channel.messages()[0];
        assert_eq!(updated.content.as_deref(), Some("after"));
        assert_eq!(
            updated
                .author
                .as_ref()
                .map(|author| author.username.as_str()),
            Some("tester")
        );
        assert_eq!(updated.reactions.len(), 1);
    }

    #[test]
    fn delete_removes_the_message() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(vec![message("1", "10", "bye")]);
        let delete = MessageDeletePayload {
            id: "1".to_owned(),
            channel_id: "10".to_owned(),
        };
        assert_eq!(
            channel.apply(MessageEvent::Deleted(delete), None),
            Some(MessageChange::Removed(0))
        );
        assert!(channel.messages().is_empty());
    }

    #[test]
    fn reactions_apply_other_sessions_and_skip_own_echoes() {
        let mut channel = ChannelMessages::new("10".to_owned());
        channel.load_history(vec![message("1", "10", "hello")]);
        let event = |name: &str, user_id: &str, emoji: serde_json::Value| {
            MessageEvent::parse(
                name,
                &json!({ "channelId": "10", "messageId": "1", "userId": user_id, "emoji": emoji }),
            )
            .unwrap()
            .unwrap()
        };
        let thumbs = json!({ "type": "unicode", "value": "👍" });
        assert_eq!(
            channel.apply(
                event("MESSAGE_REACTION_ADD", "2", thumbs.clone()),
                Some("1")
            ),
            Some(MessageChange::Updated(0))
        );
        assert_eq!(channel.messages()[0].reactions[0].count, 1);
        assert!(!channel.messages()[0].reactions[0].me);

        assert_eq!(
            channel.apply(
                event("MESSAGE_REACTION_ADD", "1", thumbs.clone()),
                Some("1")
            ),
            Some(MessageChange::Updated(0))
        );
        assert_eq!(channel.messages()[0].reactions[0].count, 2);
        assert!(channel.messages()[0].reactions[0].me);
        assert_eq!(
            channel.apply(
                event("MESSAGE_REACTION_ADD", "1", thumbs.clone()),
                Some("1")
            ),
            None
        );
        assert_eq!(channel.messages()[0].reactions[0].count, 2);

        assert_eq!(
            channel.toggle_reaction(
                "1",
                &ReactionEmoji::Unicode {
                    value: "👍".to_owned()
                }
            ),
            Some(false)
        );
        assert_eq!(channel.messages()[0].reactions[0].count, 1);
        assert_eq!(
            channel.apply(
                event("MESSAGE_REACTION_REMOVE", "1", thumbs.clone()),
                Some("1")
            ),
            None
        );
        assert_eq!(channel.messages()[0].reactions[0].count, 1);

        let custom = |name: &str| {
            json!({ "type": "expression", "expression": {
                "id": "9", "name": name, "assetHash": "a", "animated": false, "type": 0
            }})
        };
        channel.apply(
            event("MESSAGE_REACTION_ADD", "2", custom("party")),
            Some("1"),
        );
        channel.apply(
            event("MESSAGE_REACTION_ADD", "3", custom("renamed")),
            Some("1"),
        );
        assert_eq!(channel.messages()[0].reactions.len(), 2);
        assert_eq!(channel.messages()[0].reactions[1].count, 2);
    }

    #[test]
    fn prepending_older_history_skips_duplicates_and_tracks_more() {
        let mut channel = ChannelMessages::new("10".to_owned());
        let full_page: Vec<Message> = (100..100 + HISTORY_PAGE_SIZE)
            .map(|id| message(&id.to_string(), "10", "page"))
            .collect();
        channel.load_history(full_page);
        assert!(channel.has_more_history());
        assert_eq!(channel.oldest_message_id(), Some("100"));

        let inserted = channel.prepend_history(vec![
            message("98", "10", "older"),
            message("99", "10", "old"),
            message("100", "10", "duplicate"),
        ]);
        assert_eq!(inserted, 2);
        assert!(!channel.has_more_history());
        assert_eq!(channel.oldest_message_id(), Some("98"));
        assert_eq!(channel.messages().len(), HISTORY_PAGE_SIZE + 2);
    }

    #[test]
    fn parses_gateway_event_names() {
        let data = json!({ "id": "1", "channelId": "10" });
        let parsed = MessageEvent::parse("MESSAGE_DELETE", &data).unwrap();
        assert!(matches!(parsed, Some(MessageEvent::Deleted(_))));
        assert!(
            MessageEvent::parse("TYPING_START", &data)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn preserves_message_attachments() {
        let message = Message::deserialize(&json!({
            "id": "1",
            "channelId": "10",
            "content": null,
            "createdAt": "2026-11-15T12:00:00.000+00:00",
            "authorId": "1",
            "attachments": [{
                "id": "2",
                "filename": "image.png",
                "size": 2048,
                "contentType": "image/png",
                "url": "https://cdn.example/image.png",
                "spoiler": true
            }],
            "edited": false
        }))
        .unwrap();

        assert_eq!(message.attachments[0].filename, "image.png");
        assert!(message.attachments[0].spoiler);
    }
}
