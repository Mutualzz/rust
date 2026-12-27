use std::time::Duration;

use gpui::App;
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_guide::{
    SPACE_GUIDE_STALE_SECS, SPACE_GUIDE_TODO_ACTION_CHAT, SPACE_GUIDE_TODO_ACTION_VIEW, SpaceGuide,
    is_space_guide_active, mark_todos_done, pending_guide_todos, space_guide_query_key,
};
use mutualzz_client::space_onboarding::{
    ONBOARDING_STALE_SECS, SpaceOnboarding, onboarding_query_key,
};

use crate::stores::{client_state_store, query_client};

pub struct ActiveSpaceGuide {
    pub guide: Option<SpaceGuide>,
    pub loading: bool,
}

pub fn ensure_space_onboarding(rest: &RestClient, space_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    query_client::ensure(
        &onboarding_query_key(&space_id),
        QueryOptions::stale_after(Duration::from_secs(ONBOARDING_STALE_SECS)),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            async move { rest.space_onboarding(&space_id).await }
        },
        cx,
    );
}

pub fn ensure_space_guide(rest: &RestClient, space_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    query_client::ensure(
        &space_guide_query_key(&space_id),
        QueryOptions::stale_after(Duration::from_secs(SPACE_GUIDE_STALE_SECS)),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            async move { rest.space_guide(&space_id).await }
        },
        cx,
    );
}

pub fn space_guide(space_id: &str, cx: &App) -> Option<SpaceGuide> {
    query_client::data::<SpaceGuide>(&space_guide_query_key(space_id), cx).cloned()
}

pub fn active_space_guide(rest: &RestClient, space_id: &str, cx: &mut App) -> ActiveSpaceGuide {
    ensure_space_onboarding(rest, space_id, cx);
    let onboarding_key = onboarding_query_key(space_id);
    let onboarding = query_client::data::<SpaceOnboarding>(&onboarding_key, cx).cloned();
    let onboarding_loading = query_client::state(&onboarding_key, cx).is_loading();
    let enabled = onboarding
        .as_ref()
        .is_some_and(|onboarding| onboarding.enabled);
    if enabled {
        ensure_space_guide(rest, space_id, cx);
    }
    let guide_loading =
        enabled && query_client::state(&space_guide_query_key(space_id), cx).is_loading();
    let guide = space_guide(space_id, cx)
        .filter(|guide| is_space_guide_active(onboarding.as_ref(), Some(guide)));
    ActiveSpaceGuide {
        guide,
        loading: onboarding_loading || guide_loading,
    }
}

pub fn mark_space_guide_todos_done(space_id: &str, todo_ids: &[String], cx: &mut App) {
    if todo_ids.is_empty() {
        return;
    }
    query_client::update_data::<SpaceGuide>(
        &space_guide_query_key(space_id),
        |guide| mark_todos_done(guide, todo_ids),
        cx,
    );
}

pub fn track_guide_channel_view(rest: &RestClient, space_id: &str, channel_id: &str, cx: &mut App) {
    let active = active_space_guide(rest, space_id, cx);
    let todo_ids = pending_guide_todos(
        active.guide.as_ref(),
        channel_id,
        SPACE_GUIDE_TODO_ACTION_VIEW,
    );
    if todo_ids.is_empty() {
        return;
    }
    mark_space_guide_todos_done(space_id, &todo_ids, cx);
    for todo_id in todo_ids {
        let rest = rest.clone();
        let request_space_id = space_id.to_owned();
        let task = Tokio::spawn_result(cx, async move {
            rest.complete_guide_todo(&request_space_id, &todo_id).await
        });
        let failed_space_id = space_id.to_owned();
        cx.spawn(async move |cx| {
            if task.await.is_err() {
                cx.update(|cx| query_client::invalidate(&["space", &failed_space_id, "guide"], cx));
            }
        })
        .detach();
    }
}

pub fn mark_chat_guide_todos_done(channel_id: &str, cx: &mut App) {
    let Some(space_id) = client_state_store::get(cx).and_then(|state| {
        state
            .read(cx)
            .channels
            .get(channel_id)
            .and_then(|channel| channel.space_id.clone())
    }) else {
        return;
    };
    let todo_ids = pending_guide_todos(
        space_guide(&space_id, cx).as_ref(),
        channel_id,
        SPACE_GUIDE_TODO_ACTION_CHAT,
    );
    mark_space_guide_todos_done(&space_id, &todo_ids, cx);
}
