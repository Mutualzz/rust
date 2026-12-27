use std::cmp::Ordering;
use std::collections::HashMap;

use chrono::{SecondsFormat, Utc};

use super::{
    BridgeFeedEntry, BridgeFeedKind, BridgeFeedSource, BridgeOnlinePlayer, BridgeSummary,
    BridgeUnreadState,
};
use crate::generate_snowflake;

const MAX_PER_BRIDGE: usize = 200;
const MAX_QUEUE_ATTEMPTS: u32 = 3;
const PREPEND_HAS_MORE_THRESHOLD: usize = 50;
const HYDRATE_HAS_MORE_THRESHOLD: usize = 100;
pub const BRIDGE_PENDING_AUTHOR: &str = "You";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedBridgeSend {
    pub local_id: String,
    pub bridge_id: String,
    pub content: String,
    pub attempts: u32,
}

#[derive(Debug, Clone, Default)]
pub struct BridgeChat {
    entries_by_bridge: HashMap<String, Vec<BridgeFeedEntry>>,
    players_by_bridge: HashMap<String, Vec<BridgeOnlinePlayer>>,
    unread_by_bridge: HashMap<String, BridgeUnreadState>,
    space_id_by_bridge: HashMap<String, String>,
    has_more_by_bridge: HashMap<String, bool>,
    send_queue: Vec<QueuedBridgeSend>,
}

fn compare_entries(first: &BridgeFeedEntry, second: &BridgeFeedEntry) -> Ordering {
    first
        .at
        .cmp(&second.at)
        .then_with(|| first.id.cmp(&second.id))
}

fn sort_entries(entries: &mut [BridgeFeedEntry]) {
    entries.sort_by(compare_entries);
}

fn keep_last(entries: &mut Vec<BridgeFeedEntry>, limit: usize) {
    if entries.len() > limit {
        entries.drain(..entries.len() - limit);
    }
}

fn merge_entries(
    incoming: Vec<BridgeFeedEntry>,
    current: &[BridgeFeedEntry],
) -> Vec<BridgeFeedEntry> {
    let mut by_id: HashMap<String, BridgeFeedEntry> = HashMap::new();
    for entry in incoming {
        by_id.insert(entry.id.clone(), entry);
    }
    for entry in current {
        by_id.insert(entry.id.clone(), entry.clone());
    }
    let mut merged: Vec<BridgeFeedEntry> = by_id.into_values().collect();
    sort_entries(&mut merged);
    merged
}

fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

impl BridgeChat {
    pub fn entries_for(&self, bridge_id: &str) -> &[BridgeFeedEntry] {
        self.entries_by_bridge
            .get(bridge_id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn players_for(&self, bridge_id: &str) -> &[BridgeOnlinePlayer] {
        self.players_by_bridge
            .get(bridge_id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn unread_for(&self, bridge_id: &str) -> Option<&BridgeUnreadState> {
        self.unread_by_bridge.get(bridge_id)
    }

    pub fn has_any_unread(&self) -> bool {
        self.unread_by_bridge.values().any(|state| state.unread)
    }

    pub fn has_unread_for_space(&self, space_id: &str) -> bool {
        self.space_id_by_bridge
            .iter()
            .any(|(bridge_id, bridge_space_id)| {
                bridge_space_id == space_id
                    && self
                        .unread_by_bridge
                        .get(bridge_id)
                        .is_some_and(|state| state.unread)
            })
    }

    pub fn known_online_count(&self, bridge_id: &str) -> Option<usize> {
        self.players_by_bridge.get(bridge_id).map(Vec::len)
    }

    pub fn space_id_for(&self, bridge_id: &str) -> Option<&str> {
        self.space_id_by_bridge.get(bridge_id).map(String::as_str)
    }

    pub fn has_more(&self, bridge_id: &str) -> bool {
        self.has_more_by_bridge
            .get(bridge_id)
            .copied()
            .unwrap_or(true)
    }

    pub fn add(&mut self, entry: BridgeFeedEntry) {
        let current = self
            .entries_by_bridge
            .entry(entry.bridge_id.clone())
            .or_default();
        if current.iter().any(|existing| existing.id == entry.id) {
            return;
        }

        let is_newest = current
            .last()
            .is_none_or(|last| compare_entries(&entry, last) != Ordering::Less);
        current.push(entry.clone());
        if !is_newest {
            sort_entries(current);
        }
        keep_last(current, MAX_PER_BRIDGE);

        if let Some(uuid) = entry.uuid.as_ref() {
            match entry.kind {
                BridgeFeedKind::Join => self.upsert_player(
                    &entry.bridge_id,
                    BridgeOnlinePlayer {
                        uuid: uuid.clone(),
                        name: entry.name.clone(),
                        server_id: entry.server_id.clone(),
                        linked_user: entry.linked_user.clone(),
                    },
                ),
                BridgeFeedKind::Leave => self.remove_player(&entry.bridge_id, uuid),
                _ => {}
            }
        }

        if !entry.pending {
            self.touch_last_message(&entry.bridge_id, &entry.id);
        }
    }

    pub fn prepend(&mut self, bridge_id: &str, entries: Vec<BridgeFeedEntry>) {
        if entries.is_empty() {
            self.has_more_by_bridge.insert(bridge_id.to_owned(), false);
            return;
        }
        let received = entries.len();
        let mut merged = merge_entries(entries, self.entries_for(bridge_id));
        keep_last(&mut merged, MAX_PER_BRIDGE * 2);
        self.entries_by_bridge.insert(bridge_id.to_owned(), merged);
        self.has_more_by_bridge
            .insert(bridge_id.to_owned(), received >= PREPEND_HAS_MORE_THRESHOLD);
    }

    pub fn hydrate(&mut self, bridge_id: &str, entries: Vec<BridgeFeedEntry>) {
        let received = entries.len();
        let mut merged = merge_entries(entries, self.entries_for(bridge_id));
        keep_last(&mut merged, MAX_PER_BRIDGE);
        self.entries_by_bridge.insert(bridge_id.to_owned(), merged);
        if received > 0 {
            self.has_more_by_bridge
                .insert(bridge_id.to_owned(), received >= HYDRATE_HAS_MORE_THRESHOLD);
        }
    }

    pub fn set_players(&mut self, bridge_id: &str, players: Vec<BridgeOnlinePlayer>) {
        self.players_by_bridge.insert(bridge_id.to_owned(), players);
    }

    pub fn upsert_player(&mut self, bridge_id: &str, player: BridgeOnlinePlayer) {
        let players = self
            .players_by_bridge
            .entry(bridge_id.to_owned())
            .or_default();
        players.retain(|existing| existing.uuid != player.uuid);
        players.push(player);
    }

    pub fn remove_player(&mut self, bridge_id: &str, uuid: &str) {
        if let Some(players) = self.players_by_bridge.get_mut(bridge_id) {
            players.retain(|player| player.uuid != uuid);
        }
    }

    pub fn set_unread(&mut self, bridge_id: &str, state: BridgeUnreadState) {
        self.unread_by_bridge.insert(bridge_id.to_owned(), state);
    }

    pub fn set_unread_from_list(&mut self, bridges: &[BridgeSummary]) {
        for bridge in bridges {
            self.set_unread(&bridge.id, bridge.unread_state());
            if !bridge.space_id.is_empty() {
                self.space_id_by_bridge
                    .insert(bridge.id.clone(), bridge.space_id.clone());
            }
        }
    }

    pub fn mark_acked(&mut self, bridge_id: &str, last_acked_id: &str) {
        let last_message_id = self
            .unread_by_bridge
            .get(bridge_id)
            .and_then(|state| state.last_message_id.clone())
            .unwrap_or_else(|| last_acked_id.to_owned());
        self.unread_by_bridge.insert(
            bridge_id.to_owned(),
            BridgeUnreadState {
                last_message_id: Some(last_message_id),
                last_acked_id: Some(last_acked_id.to_owned()),
                unread: false,
            },
        );
    }

    pub fn apply_remote_ack(&mut self, bridge_id: &str, last_acked_id: &str) {
        let has_newer_message = self
            .unread_by_bridge
            .get(bridge_id)
            .and_then(|state| state.last_message_id.as_deref())
            .is_some_and(|last_message_id| last_message_id != last_acked_id);
        if !has_newer_message {
            self.mark_acked(bridge_id, last_acked_id);
        }
    }

    pub fn touch_last_message(&mut self, bridge_id: &str, message_id: &str) {
        let last_acked_id = self
            .unread_by_bridge
            .get(bridge_id)
            .and_then(|state| state.last_acked_id.clone());
        let unread = !message_id.is_empty() && last_acked_id.as_deref() != Some(message_id);
        self.unread_by_bridge.insert(
            bridge_id.to_owned(),
            BridgeUnreadState {
                last_message_id: Some(message_id.to_owned()),
                last_acked_id,
                unread,
            },
        );
    }

    pub fn enqueue_send(&mut self, bridge_id: &str, content: &str) -> String {
        let local_id = format!("pending:{}", generate_snowflake());
        self.send_queue.push(QueuedBridgeSend {
            local_id: local_id.clone(),
            bridge_id: bridge_id.to_owned(),
            content: content.to_owned(),
            attempts: 0,
        });
        self.add(BridgeFeedEntry {
            id: local_id.clone(),
            bridge_id: bridge_id.to_owned(),
            server_id: String::new(),
            source: BridgeFeedSource::App,
            kind: BridgeFeedKind::Chat,
            name: BRIDGE_PENDING_AUTHOR.to_owned(),
            content: Some(content.to_owned()),
            uuid: None,
            user_id: None,
            avatar_url: None,
            advancement: None,
            prison: None,
            linked_user: None,
            at: now_iso(),
            pending: true,
            failed: false,
        });
        local_id
    }

    pub fn take_queue_for(&mut self, bridge_id: &str) -> Vec<QueuedBridgeSend> {
        let (taken, kept) = std::mem::take(&mut self.send_queue)
            .into_iter()
            .partition(|item| item.bridge_id == bridge_id);
        self.send_queue = kept;
        taken
    }

    pub fn requeue(&mut self, item: QueuedBridgeSend) -> bool {
        if item.attempts >= MAX_QUEUE_ATTEMPTS {
            self.mark_failed(&item.local_id, &item.bridge_id);
            return false;
        }
        self.send_queue.push(QueuedBridgeSend {
            attempts: item.attempts + 1,
            ..item
        });
        true
    }

    pub fn resolve_pending(&mut self, local_id: &str, bridge_id: &str, entry: BridgeFeedEntry) {
        let entry_id = entry.id.clone();
        let entries = self
            .entries_by_bridge
            .entry(bridge_id.to_owned())
            .or_default();
        entries.retain(|existing| existing.id != local_id);
        if !entries.iter().any(|existing| existing.id == entry.id) {
            entries.push(BridgeFeedEntry {
                pending: false,
                failed: false,
                ..entry
            });
        }
        sort_entries(entries);
        keep_last(entries, MAX_PER_BRIDGE);
        self.touch_last_message(bridge_id, &entry_id);
    }

    pub fn mark_failed(&mut self, local_id: &str, bridge_id: &str) {
        if let Some(entries) = self.entries_by_bridge.get_mut(bridge_id) {
            for entry in entries.iter_mut().filter(|entry| entry.id == local_id) {
                entry.pending = false;
                entry.failed = true;
            }
        }
    }

    pub fn clear(&mut self, bridge_id: &str) {
        self.entries_by_bridge.remove(bridge_id);
        self.players_by_bridge.remove(bridge_id);
        self.has_more_by_bridge.remove(bridge_id);
        self.unread_by_bridge.remove(bridge_id);
        self.space_id_by_bridge.remove(bridge_id);
        self.send_queue.retain(|item| item.bridge_id != bridge_id);
    }

    pub fn clear_all(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, at: &str) -> BridgeFeedEntry {
        BridgeFeedEntry {
            id: id.to_owned(),
            bridge_id: "bridge".to_owned(),
            server_id: "survival".to_owned(),
            source: BridgeFeedSource::Minecraft,
            kind: BridgeFeedKind::Chat,
            name: "Steve".to_owned(),
            content: Some("hello".to_owned()),
            uuid: None,
            user_id: None,
            avatar_url: None,
            advancement: None,
            prison: None,
            linked_user: None,
            at: at.to_owned(),
            pending: false,
            failed: false,
        }
    }

    fn ids(chat: &BridgeChat) -> Vec<&str> {
        chat.entries_for("bridge")
            .iter()
            .map(|entry| entry.id.as_str())
            .collect()
    }

    fn minute(value: u32) -> String {
        format!("2026-11-24T10:{value:02}:00.000Z")
    }

    #[test]
    fn add_skips_duplicates_and_sorts_late_entries() {
        let mut chat = BridgeChat::default();
        chat.add(entry("b", &minute(2)));
        chat.add(entry("a", &minute(1)));
        chat.add(entry("b", &minute(2)));
        assert_eq!(ids(&chat), ["a", "b"]);
    }

    #[test]
    fn add_keeps_the_newest_two_hundred() {
        let mut chat = BridgeChat::default();
        for index in 0..205 {
            chat.add(entry(&format!("{index:04}"), "2026-11-24T10:00:00.000Z"));
        }
        assert_eq!(chat.entries_for("bridge").len(), MAX_PER_BRIDGE);
        assert_eq!(chat.entries_for("bridge")[0].id, "0005");
    }

    #[test]
    fn join_and_leave_update_online_players() {
        let mut chat = BridgeChat::default();
        let mut join = entry("join", &minute(1));
        join.kind = BridgeFeedKind::Join;
        join.uuid = Some("uuid-1".to_owned());
        chat.add(join);
        assert_eq!(chat.players_for("bridge").len(), 1);

        let mut leave = entry("leave", &minute(2));
        leave.kind = BridgeFeedKind::Leave;
        leave.uuid = Some("uuid-1".to_owned());
        chat.add(leave);
        assert!(chat.players_for("bridge").is_empty());
    }

    #[test]
    fn new_entries_mark_the_bridge_unread_until_acked() {
        let mut chat = BridgeChat::default();
        chat.add(entry("a", &minute(1)));
        assert!(chat.has_any_unread());
        chat.mark_acked("bridge", "a");
        assert!(!chat.has_any_unread());
        assert_eq!(
            chat.unread_for("bridge")
                .unwrap()
                .last_message_id
                .as_deref(),
            Some("a")
        );
        chat.add(entry("b", &minute(2)));
        assert!(chat.unread_for("bridge").unwrap().unread);
    }

    #[test]
    fn remote_ack_clears_unread_only_for_the_newest_message() {
        let mut chat = BridgeChat::default();
        chat.add(entry("a", &minute(1)));
        chat.add(entry("b", &minute(2)));
        chat.apply_remote_ack("bridge", "a");
        assert!(chat.has_any_unread());
        chat.apply_remote_ack("bridge", "b");
        assert!(!chat.has_any_unread());
    }

    #[test]
    fn unread_for_space_uses_the_list_space_ids() {
        let mut chat = BridgeChat::default();
        chat.set_unread_from_list(&[BridgeSummary {
            id: "bridge".to_owned(),
            space_id: "space".to_owned(),
            name: "Survival".to_owned(),
            status: 0,
            last_message_id: Some("a".to_owned()),
            role: None,
            hub_connected: true,
            online_count: 0,
            last_acked_id: None,
            unread: true,
        }]);
        assert!(chat.has_unread_for_space("space"));
        assert!(!chat.has_unread_for_space("other"));
    }

    #[test]
    fn prepend_and_hydrate_set_has_more_from_page_size() {
        let mut chat = BridgeChat::default();
        assert!(chat.has_more("bridge"));
        chat.hydrate("bridge", vec![entry("a", &minute(5))]);
        assert!(!chat.has_more("bridge"));

        let older: Vec<BridgeFeedEntry> = (0..50)
            .map(|index| entry(&format!("old{index:02}"), "2026-11-24T09:00:00.000Z"))
            .collect();
        chat.prepend("bridge", older);
        assert!(chat.has_more("bridge"));
        assert_eq!(chat.entries_for("bridge").len(), 51);
        assert_eq!(chat.entries_for("bridge").last().unwrap().id, "a");

        chat.prepend("bridge", Vec::new());
        assert!(!chat.has_more("bridge"));
    }

    #[test]
    fn pending_sends_resolve_or_fail_after_three_retries() {
        let mut chat = BridgeChat::default();
        let local_id = chat.enqueue_send("bridge", "hi");
        assert!(chat.entries_for("bridge")[0].pending);
        assert!(!chat.has_any_unread());

        let mut queued = chat.take_queue_for("bridge");
        assert_eq!(queued.len(), 1);
        let mut item = queued.remove(0);
        for _ in 0..MAX_QUEUE_ATTEMPTS {
            assert!(chat.requeue(item));
            item = chat.take_queue_for("bridge").remove(0);
        }
        assert!(!chat.requeue(item));
        assert!(chat.entries_for("bridge")[0].failed);

        let second = chat.enqueue_send("bridge", "again");
        chat.resolve_pending(&second, "bridge", entry("app:1", &minute(59)));
        assert!(ids(&chat).contains(&"app:1"));
        assert!(!ids(&chat).contains(&second.as_str()));
        assert!(ids(&chat).contains(&local_id.as_str()));
    }

    #[test]
    fn clear_drops_everything_for_one_bridge() {
        let mut chat = BridgeChat::default();
        chat.add(entry("a", &minute(1)));
        chat.enqueue_send("bridge", "hi");
        chat.clear("bridge");
        assert!(chat.entries_for("bridge").is_empty());
        assert!(chat.unread_for("bridge").is_none());
        assert!(chat.take_queue_for("bridge").is_empty());
    }
}
