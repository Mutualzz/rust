use std::time::Duration;

use gpui::App;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{RestClient, ThreadListResponse};
use mutualzz_protocol::Forum;

use crate::stores::{client_state_store, query_client};

const FORUM_STALE_TIME: Duration = Duration::from_secs(5 * 60);
const FORUM_POSTS_STALE_TIME: Duration = Duration::from_secs(60);

pub fn forum_key(forum_id: &str) -> QueryKey {
    QueryKey::new(["forum", forum_id])
}

pub fn forum_posts_key(forum_id: &str) -> QueryKey {
    QueryKey::new(["forum-posts", forum_id])
}

pub fn ensure_forum(rest: &RestClient, forum_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let forum_id = forum_id.to_owned();
    query_client::ensure(
        &forum_key(&forum_id),
        QueryOptions::stale_after(FORUM_STALE_TIME),
        move || {
            let rest = rest.clone();
            let forum_id = forum_id.clone();
            async move { rest.forum(&forum_id).await }
        },
        cx,
    );
}

pub fn forum(forum_id: &str, cx: &App) -> Option<Forum> {
    query_client::data::<Forum>(&forum_key(forum_id), cx).cloned()
}

pub fn store_forum(forum: Forum, cx: &mut App) {
    let forum_id = forum.channel_id.clone();
    let valid_tag_ids: Vec<String> = forum.tags.iter().map(|tag| tag.id.clone()).collect();
    if let Some(state) = client_state_store::get(cx) {
        state.update(cx, |state, cx| {
            state.prune_forum_post_tags(&forum_id, &valid_tag_ids);
            cx.notify();
        });
    }
    query_client::set_data(
        &forum_key(&forum_id),
        forum,
        QueryOptions::stale_after(FORUM_STALE_TIME),
        cx,
    );
}

pub fn store_thread_list(response: ThreadListResponse, cx: &mut App) -> ThreadListResponse {
    if let Some(state) = client_state_store::get(cx) {
        let threads = response.threads.clone();
        let first_messages = response.first_messages.clone();
        state.update(cx, |state, cx| {
            for thread in threads {
                state.upsert_channel(thread);
            }
            for message in first_messages {
                state.set_forum_first_message(message);
            }
            cx.notify();
        });
    }
    response
}

pub fn ensure_forum_posts(rest: &RestClient, forum_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let forum_id = forum_id.to_owned();
    query_client::ensure_finished(
        &forum_posts_key(&forum_id),
        QueryOptions::stale_after(FORUM_POSTS_STALE_TIME),
        move || {
            let rest = rest.clone();
            let forum_id = forum_id.clone();
            async move { rest.threads(&forum_id, false, None, &[]).await }
        },
        |response, cx| {
            store_thread_list(response, cx);
            true
        },
        cx,
    );
}

pub fn forum_posts_loading(forum_id: &str, cx: &App) -> bool {
    query_client::data::<bool>(&forum_posts_key(forum_id), cx).is_none()
}

pub fn apply_dispatch(name: &str, data: &serde_json::Value, cx: &mut App) -> anyhow::Result<()> {
    if name == "FORUM_UPDATE" {
        let forum: Forum = serde_json::from_value(data.clone())?;
        store_forum(forum, cx);
    }
    Ok(())
}
