use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, Entity, Global, Task};
use mutualzz_client::ClientState;
use mutualzz_client::mentions::normalize_member_query;
use mutualzz_protocol::{Opcode, SpaceMemberPayload};
use serde_json::{Value, json};

use crate::stores::gateway_requests;

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);
const REPEAT_GUARD: Duration = Duration::from_secs(30);

#[derive(Default)]
struct MemberSearch {
    claims: HashMap<String, Instant>,
    pending: Option<Task<()>>,
}

impl Global for MemberSearch {}

fn claim(key: String, cx: &mut App) -> bool {
    let search = cx.default_global::<MemberSearch>();
    if search
        .claims
        .get(&key)
        .is_some_and(|claimed_at| claimed_at.elapsed() < REPEAT_GUARD)
    {
        return false;
    }
    search.claims.insert(key, Instant::now());
    true
}

pub fn search(state: &Entity<ClientState>, space_id: &str, query: &str, cx: &mut App) {
    let Some(normalized) = normalize_member_query(query) else {
        cx.default_global::<MemberSearch>().pending = None;
        return;
    };
    let state = state.clone();
    let space_id = space_id.to_owned();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(SEARCH_DEBOUNCE).await;
        let request = cx.update(|cx| {
            claim(format!("{space_id}:query:{normalized}"), cx).then(|| {
                gateway_requests::request(
                    Opcode::RequestSpaceMembers,
                    json!({ "spaceId": space_id, "query": normalized }),
                    cx,
                )
            })
        });
        let Some(request) = request else {
            return;
        };
        let Ok(ack) = request.await else {
            return;
        };
        if ack.get("ok").and_then(Value::as_bool) != Some(true) {
            return;
        }
        let members: Vec<SpaceMemberPayload> = ack
            .get("members")
            .cloned()
            .and_then(|members| serde_json::from_value(members).ok())
            .unwrap_or_default();
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.receive_space_members(&space_id, members);
                cx.notify();
            });
        });
    });
    cx.default_global::<MemberSearch>().pending = Some(task);
}

const MAX_ROLE_MEMBER_RESULTS: usize = 1000;

pub fn request_role(state: &Entity<ClientState>, space_id: &str, role_id: &str, cx: &mut App) {
    if !claim(format!("{space_id}:role:{role_id}"), cx) {
        return;
    }
    send_member_request(
        state,
        space_id,
        json!({ "spaceId": space_id, "roleId": role_id, "limit": MAX_ROLE_MEMBER_RESULTS }),
        cx,
    );
}

pub fn request_some(state: &Entity<ClientState>, space_id: &str, limit: usize, cx: &mut App) {
    if !claim(format!("{space_id}:page:{limit}"), cx) {
        return;
    }
    send_member_request(
        state,
        space_id,
        json!({ "spaceId": space_id, "roleId": space_id, "limit": limit }),
        cx,
    );
}

fn send_member_request(state: &Entity<ClientState>, space_id: &str, payload: Value, cx: &mut App) {
    let state = state.clone();
    let space_id = space_id.to_owned();
    let request = gateway_requests::request(Opcode::RequestSpaceMembers, payload, cx);
    cx.spawn(async move |cx| {
        let Ok(ack) = request.await else {
            return;
        };
        if ack.get("ok").and_then(Value::as_bool) != Some(true) {
            return;
        }
        let members: Vec<SpaceMemberPayload> = ack
            .get("members")
            .cloned()
            .and_then(|members| serde_json::from_value(members).ok())
            .unwrap_or_default();
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.receive_space_members(&space_id, members);
                cx.notify();
            });
        });
    })
    .detach();
}

#[derive(Default)]
struct MutualMemberSearch {
    pending: Option<Task<()>>,
}

impl Global for MutualMemberSearch {}

pub fn search_mutual(state: &Entity<ClientState>, query: &str, cx: &mut App) {
    let Some(normalized) = normalize_member_query(query) else {
        cx.default_global::<MutualMemberSearch>().pending = None;
        return;
    };
    let state = state.clone();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(SEARCH_DEBOUNCE).await;
        let request = cx.update(|cx| {
            gateway_requests::request(
                Opcode::RequestSpaceMembers,
                json!({ "query": normalized }),
                cx,
            )
        });
        let Ok(ack) = request.await else {
            return;
        };
        if ack.get("ok").and_then(Value::as_bool) != Some(true) {
            return;
        }
        let members: Vec<SpaceMemberPayload> = ack
            .get("members")
            .cloned()
            .and_then(|members| serde_json::from_value(members).ok())
            .unwrap_or_default();
        let mut members_by_space: HashMap<String, Vec<SpaceMemberPayload>> = HashMap::new();
        for member in members {
            members_by_space
                .entry(member.space_id.clone())
                .or_default()
                .push(member);
        }
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                for (space_id, members) in members_by_space {
                    if state.spaces.iter().any(|space| space.id == space_id) {
                        state.receive_space_members(&space_id, members);
                    }
                }
                cx.notify();
            });
        });
    });
    cx.default_global::<MutualMemberSearch>().pending = Some(task);
}

const LOOKUP_BATCH_DELAY: Duration = Duration::from_millis(50);
const LOOKUP_BATCH_SIZE: usize = 100;
const NOT_FOUND_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
struct MemberLookup {
    queued: HashMap<String, Vec<String>>,
    requested: HashMap<String, Instant>,
    not_found: HashMap<String, Instant>,
    flush: Option<Task<()>>,
}

impl Global for MemberLookup {}

fn lookup_key(space_id: &str, user_id: &str) -> String {
    format!("{space_id}:{user_id}")
}

pub fn prune_expired(cx: &mut App) {
    let lookup = cx.default_global::<MemberLookup>();
    lookup
        .not_found
        .retain(|_key, missing_at| missing_at.elapsed() < NOT_FOUND_TTL);
    lookup
        .requested
        .retain(|_key, requested_at| requested_at.elapsed() < NOT_FOUND_TTL);
}

pub fn request_members(
    state: &Entity<ClientState>,
    space_id: &str,
    user_ids: impl IntoIterator<Item = String>,
    cx: &mut App,
) {
    let lookup = cx.default_global::<MemberLookup>();
    let mut added = false;
    for user_id in user_ids {
        let key = lookup_key(space_id, &user_id);
        let recently_missing = lookup
            .not_found
            .get(&key)
            .is_some_and(|missing_at| missing_at.elapsed() < NOT_FOUND_TTL);
        let in_flight = lookup
            .requested
            .get(&key)
            .is_some_and(|requested_at| requested_at.elapsed() < NOT_FOUND_TTL);
        if recently_missing || in_flight {
            continue;
        }
        lookup.requested.insert(key, Instant::now());
        lookup
            .queued
            .entry(space_id.to_owned())
            .or_default()
            .push(user_id);
        added = true;
    }
    if !added || lookup.flush.is_some() {
        return;
    }
    let state = state.clone();
    let flush = cx.spawn(async move |cx| {
        cx.background_executor().timer(LOOKUP_BATCH_DELAY).await;
        let queued = cx.update(|cx| {
            let lookup = cx.default_global::<MemberLookup>();
            lookup.flush = None;
            std::mem::take(&mut lookup.queued)
        });
        for (space_id, user_ids) in queued {
            for batch in user_ids.chunks(LOOKUP_BATCH_SIZE) {
                let batch = batch.to_vec();
                let request = cx.update(|cx| {
                    gateway_requests::request(
                        Opcode::RequestSpaceMembers,
                        json!({ "spaceId": space_id, "userIds": batch }),
                        cx,
                    )
                });
                let state = state.clone();
                let space_id = space_id.clone();
                cx.spawn(async move |cx| {
                    let ack = request.await.ok();
                    cx.update(|cx| {
                        let members: Vec<SpaceMemberPayload> = ack
                            .as_ref()
                            .filter(|ack| ack.get("ok").and_then(Value::as_bool) == Some(true))
                            .and_then(|ack| ack.get("members").cloned())
                            .and_then(|members| serde_json::from_value(members).ok())
                            .unwrap_or_default();
                        let not_found: Vec<String> = ack
                            .as_ref()
                            .and_then(|ack| ack.get("notFound").cloned())
                            .and_then(|missing| serde_json::from_value(missing).ok())
                            .unwrap_or_default();
                        let lookup = cx.default_global::<MemberLookup>();
                        for user_id in &batch {
                            lookup.requested.remove(&lookup_key(&space_id, user_id));
                        }
                        for user_id in not_found {
                            lookup
                                .not_found
                                .insert(lookup_key(&space_id, &user_id), Instant::now());
                        }
                        if !members.is_empty() {
                            state.update(cx, |state, cx| {
                                state.receive_space_members(&space_id, members);
                                cx.notify();
                            });
                        }
                    });
                })
                .detach();
            }
        }
    });
    cx.default_global::<MemberLookup>().flush = Some(flush);
}
