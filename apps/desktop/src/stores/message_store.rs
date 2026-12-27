use std::collections::HashMap;

use gpui::{App, Global, Pixels};
use mutualzz_client::{ChannelMessages, MessageEvent};

const MAX_SAVED_SCROLL_ANCHORS: usize = 10;
const RETAINED_MESSAGE_COUNT: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct ScrollAnchor {
    pub message_id: String,
    pub offset_in_item: Pixels,
}

#[derive(Default)]
pub struct MessageStore {
    channels: HashMap<String, ChannelMessages>,
    scroll_anchors: Vec<(String, ScrollAnchor)>,
}

impl Global for MessageStore {}

pub fn init(cx: &mut App) {
    cx.set_global(MessageStore::default());
}

pub fn take(channel_id: &str, cx: &mut App) -> Option<(ChannelMessages, Option<ScrollAnchor>)> {
    let store = cx.global_mut::<MessageStore>();
    let messages = store.channels.remove(channel_id)?;
    let anchor = store
        .scroll_anchors
        .iter()
        .position(|(anchored_id, _anchor)| anchored_id == channel_id)
        .map(|index| store.scroll_anchors.remove(index).1);
    Some((messages, anchor))
}

pub fn stash(messages: ChannelMessages, anchor: Option<ScrollAnchor>, cx: &mut App) {
    let store = cx.global_mut::<MessageStore>();
    let channel_id = messages.channel_id().to_owned();
    store
        .scroll_anchors
        .retain(|(anchored_id, _anchor)| *anchored_id != channel_id);
    if let Some(anchor) = anchor {
        store.scroll_anchors.push((channel_id.clone(), anchor));
        if store.scroll_anchors.len() > MAX_SAVED_SCROLL_ANCHORS {
            let (oldest_channel_id, _anchor) = store.scroll_anchors.remove(0);
            if let Some(oldest) = store.channels.get_mut(&oldest_channel_id) {
                oldest.prune(RETAINED_MESSAGE_COUNT);
            }
        }
    }
    store.channels.insert(channel_id, messages);
}

pub fn apply(event: MessageEvent, current_user_id: Option<&str>, cx: &mut App) {
    if let Some(channel) = cx
        .global_mut::<MessageStore>()
        .channels
        .get_mut(event.channel_id())
    {
        channel.apply(event, current_user_id);
    }
}

pub fn has_message(channel_id: &str, message_id: &str, cx: &App) -> bool {
    cx.global::<MessageStore>()
        .channels
        .get(channel_id)
        .is_some_and(|channel| {
            channel
                .messages()
                .iter()
                .any(|message| message.id == message_id)
        })
}

pub fn author_ids_by_channel(cx: &App) -> Vec<(String, Vec<String>)> {
    cx.global::<MessageStore>()
        .channels
        .iter()
        .map(|(channel_id, messages)| (channel_id.clone(), messages.author_ids()))
        .collect()
}

pub fn fail_queued(channel_id: &str, nonce: &str, error: String, cx: &mut App) {
    if let Some(channel) = cx.global_mut::<MessageStore>().channels.get_mut(channel_id) {
        channel.fail_queued(nonce, error);
    }
}

pub fn remove_queued(channel_id: &str, nonce: &str, cx: &mut App) {
    if let Some(channel) = cx.global_mut::<MessageStore>().channels.get_mut(channel_id) {
        channel.remove_queued(nonce);
    }
}

pub fn clear(cx: &mut App) {
    let store = cx.global_mut::<MessageStore>();
    store.channels.clear();
    store.scroll_anchors.clear();
}
