use std::collections::HashSet;
use std::time::Duration;

use gpui::{App, Global, Task};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_events::{
    SPACE_EVENT_INTERESTED_STALE_SECS, SPACE_EVENTS_STALE_SECS, SpaceEvent, SpaceEventBody,
    SpaceEventDeletePayload, SpaceEventInterestedUser, SpaceEventUserPayload, apply_interest,
    remove_event, set_interest_optimistic, space_event_interested_query_key,
    space_events_query_key, upsert_event,
};
use mutualzz_client::{AvatarFile, RestClient, format_rest_error};
use mutualzz_i18n::t;

use crate::components::toast;
use crate::stores::query_client;

#[derive(Default)]
struct SpaceEventPending {
    status: HashSet<String>,
    interest: HashSet<String>,
}

impl Global for SpaceEventPending {}

fn events_options() -> QueryOptions {
    QueryOptions::stale_after(Duration::from_secs(SPACE_EVENTS_STALE_SECS))
}

pub fn ensure_space_events(rest: &RestClient, space_id: &str, cx: &mut App) {
    if space_id.is_empty() {
        return;
    }
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    query_client::ensure(
        &space_events_query_key(&space_id),
        events_options(),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            async move { rest.space_events(&space_id).await }
        },
        cx,
    );
}

pub fn space_events(space_id: &str, cx: &App) -> Option<Vec<SpaceEvent>> {
    query_client::data::<Vec<SpaceEvent>>(&space_events_query_key(space_id), cx).cloned()
}

pub fn space_events_loading(space_id: &str, cx: &App) -> bool {
    query_client::state(&space_events_query_key(space_id), cx).is_loading()
}

pub fn ensure_interested(rest: &RestClient, space_id: &str, event_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    let event_id = event_id.to_owned();
    query_client::ensure(
        &space_event_interested_query_key(&space_id, &event_id),
        QueryOptions::stale_after(Duration::from_secs(SPACE_EVENT_INTERESTED_STALE_SECS)),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            let event_id = event_id.clone();
            async move { rest.space_event_interested(&space_id, &event_id).await }
        },
        cx,
    );
}

pub fn interested(
    space_id: &str,
    event_id: &str,
    cx: &App,
) -> Option<Vec<SpaceEventInterestedUser>> {
    query_client::data::<Vec<SpaceEventInterestedUser>>(
        &space_event_interested_query_key(space_id, event_id),
        cx,
    )
    .cloned()
}

pub fn interested_loading(space_id: &str, event_id: &str, cx: &App) -> bool {
    query_client::state(&space_event_interested_query_key(space_id, event_id), cx).is_loading()
}

pub fn store_event(event: SpaceEvent, interested: Option<bool>, cx: &mut App) {
    let key = space_events_query_key(&event.space_id);
    query_client::update_data::<Vec<SpaceEvent>>(
        &key,
        move |events| upsert_event(events, event, interested),
        cx,
    );
}

pub fn is_dispatch(name: &str) -> bool {
    matches!(
        name,
        "SPACE_EVENT_CREATE"
            | "SPACE_EVENT_UPDATE"
            | "SPACE_EVENT_DELETE"
            | "SPACE_EVENT_USER_ADD"
            | "SPACE_EVENT_USER_REMOVE"
    )
}

pub fn apply_dispatch(
    name: &str,
    data: &serde_json::Value,
    my_id: Option<&str>,
    cx: &mut App,
) -> anyhow::Result<()> {
    match name {
        "SPACE_EVENT_CREATE" | "SPACE_EVENT_UPDATE" => {
            let event: SpaceEvent = serde_json::from_value(data.clone())?;
            store_event(event, None, cx);
        }
        "SPACE_EVENT_DELETE" => {
            let payload: SpaceEventDeletePayload = serde_json::from_value(data.clone())?;
            query_client::update_data::<Vec<SpaceEvent>>(
                &space_events_query_key(&payload.space_id),
                |events| remove_event(events, &payload.id),
                cx,
            );
        }
        "SPACE_EVENT_USER_ADD" | "SPACE_EVENT_USER_REMOVE" => {
            let payload: SpaceEventUserPayload = serde_json::from_value(data.clone())?;
            let added = name == "SPACE_EVENT_USER_ADD";
            query_client::update_data::<Vec<SpaceEvent>>(
                &space_events_query_key(&payload.space_id),
                |events| apply_interest(events, &payload, added, my_id),
                cx,
            );
            query_client::invalidate(
                &[
                    "spaces",
                    &payload.space_id,
                    "events",
                    &payload.event_id,
                    "interested",
                ],
                cx,
            );
        }
        _ => {}
    }
    Ok(())
}

fn action_failed(error: &anyhow::Error) -> String {
    format_rest_error(error, &t("space:events.actionFailed"))
}

pub fn is_status_pending(event_id: &str, cx: &App) -> bool {
    cx.try_global::<SpaceEventPending>()
        .is_some_and(|pending| pending.status.contains(event_id))
}

pub fn is_interest_pending(event_id: &str, cx: &App) -> bool {
    cx.try_global::<SpaceEventPending>()
        .is_some_and(|pending| pending.interest.contains(event_id))
}

pub fn set_status(
    rest: &RestClient,
    space_id: &str,
    event_id: &str,
    status: u8,
    cx: &mut App,
) -> Task<bool> {
    if !cx
        .default_global::<SpaceEventPending>()
        .status
        .insert(event_id.to_owned())
    {
        return Task::ready(false);
    }
    cx.refresh_windows();
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    let request_event_id = event_id.to_owned();
    let request = Tokio::spawn_result(cx, async move {
        rest.set_space_event_status(&request_space_id, &request_event_id, status)
            .await
    });
    let event_id = event_id.to_owned();
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            cx.default_global::<SpaceEventPending>()
                .status
                .remove(&event_id);
            cx.refresh_windows();
            match result {
                Ok(event) => {
                    let interested = event.interested;
                    store_event(event, Some(interested), cx);
                    true
                }
                Err(error) => {
                    toast::show_error(action_failed(&error), cx);
                    false
                }
            }
        })
    })
}

pub fn toggle_interest(
    rest: &RestClient,
    space_id: &str,
    event_id: &str,
    interested: bool,
    cx: &mut App,
) {
    if !cx
        .default_global::<SpaceEventPending>()
        .interest
        .insert(event_id.to_owned())
    {
        return;
    }
    let key = space_events_query_key(space_id);
    let optimistic_event_id = event_id.to_owned();
    query_client::update_data::<Vec<SpaceEvent>>(
        &key,
        move |events| set_interest_optimistic(events, &optimistic_event_id, interested),
        cx,
    );
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    let request_event_id = event_id.to_owned();
    let request = Tokio::spawn_result(cx, async move {
        rest.set_space_event_interest(&request_space_id, &request_event_id, interested)
            .await
    });
    let event_id = event_id.to_owned();
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            cx.default_global::<SpaceEventPending>()
                .interest
                .remove(&event_id);
            cx.refresh_windows();
            if let Err(error) = result {
                toast::show_error(action_failed(&error), cx);
                query_client::refetch(&key, cx);
            }
        });
    })
    .detach();
}

pub fn delete_event(rest: &RestClient, space_id: &str, event_id: &str, cx: &mut App) -> Task<bool> {
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    let request_event_id = event_id.to_owned();
    let request = Tokio::spawn_result(cx, async move {
        rest.delete_space_event(&request_space_id, &request_event_id)
            .await
    });
    let space_id = space_id.to_owned();
    let event_id = event_id.to_owned();
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| match result {
            Ok(()) => {
                query_client::update_data::<Vec<SpaceEvent>>(
                    &space_events_query_key(&space_id),
                    |events| remove_event(events, &event_id),
                    cx,
                );
                true
            }
            Err(error) => {
                toast::show_error(action_failed(&error), cx);
                false
            }
        })
    })
}

pub fn save_event(
    rest: &RestClient,
    space_id: &str,
    event_id: Option<&str>,
    body: SpaceEventBody,
    cover: Option<AvatarFile>,
    cx: &mut App,
) -> Task<anyhow::Result<SpaceEvent>> {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    let event_id = event_id.map(str::to_owned);
    let request = Tokio::spawn_result(cx, async move {
        rest.save_space_event(&space_id, event_id.as_deref(), &body, cover)
            .await
    });
    cx.spawn(async move |cx| {
        let event = request.await?;
        cx.update(|cx| {
            let interested = event.interested;
            store_event(event.clone(), Some(interested), cx);
        });
        Ok(event)
    })
}
