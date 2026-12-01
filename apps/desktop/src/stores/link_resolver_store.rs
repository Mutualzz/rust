use std::time::Duration;

use gpui::{App, Global};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::link_resolver::{LinkBatch, LinkResolver, ResolvedLinks};

use crate::stores::client_state_store;

const BATCH_DELAY: Duration = Duration::from_millis(50);
const RETRY_DELAY: Duration = Duration::from_secs(30);

#[derive(Default)]
struct LinkResolverStore {
    owner_id: Option<String>,
    generation: u64,
    resolver: LinkResolver,
    is_flush_scheduled: bool,
}

impl Global for LinkResolverStore {}

fn current_user_id(cx: &App) -> Option<String> {
    client_state_store::get(cx)?
        .read(cx)
        .current_user
        .as_ref()
        .map(|user| user.id.clone())
}

pub fn post_author_id(post_id: &str, cx: &App) -> Option<String> {
    cx.try_global::<LinkResolverStore>()?
        .resolver
        .post_author_id(post_id)
        .map(str::to_owned)
}

pub fn request_post(post_id: &str, rest: &RestClient, cx: &mut App) {
    request(|resolver| resolver.request_post(post_id), rest, cx);
}

pub fn request_user(identifier: &str, rest: &RestClient, cx: &mut App) {
    request(|resolver| resolver.request_user(identifier), rest, cx);
}

fn request(add_request: impl FnOnce(&mut LinkResolver) -> bool, rest: &RestClient, cx: &mut App) {
    let Some(owner_id) = current_user_id(cx) else {
        return;
    };
    let store = cx.default_global::<LinkResolverStore>();
    if store.owner_id.as_ref() != Some(&owner_id) {
        *store = LinkResolverStore {
            owner_id: Some(owner_id),
            generation: store.generation + 1,
            ..LinkResolverStore::default()
        };
    }
    if add_request(&mut store.resolver) {
        schedule_flush(rest, cx);
    }
}

fn schedule_flush(rest: &RestClient, cx: &mut App) {
    let store = cx.default_global::<LinkResolverStore>();
    if store.is_flush_scheduled {
        return;
    }
    store.is_flush_scheduled = true;
    let generation = store.generation;
    let rest = rest.clone();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(BATCH_DELAY).await;
        cx.update(|cx| flush(generation, &rest, cx));
    })
    .detach();
}

fn flush(generation: u64, rest: &RestClient, cx: &mut App) {
    let store = cx.default_global::<LinkResolverStore>();
    if store.generation != generation {
        return;
    }
    store.is_flush_scheduled = false;
    let batch = store.resolver.take_batch();
    if store.resolver.has_queued() {
        schedule_flush(rest, cx);
    }
    if batch.is_empty() {
        return;
    }
    let request_rest = rest.clone();
    let request_batch = batch.clone();
    let fetch = Tokio::spawn_result(cx, async move {
        request_rest
            .resolve_links(&request_batch.post_ids, &request_batch.usernames)
            .await
    });
    cx.spawn(async move |cx| match fetch.await {
        Ok(links) => cx.update(|cx| apply(generation, links, cx)),
        Err(error) => {
            eprintln!("failed to resolve links: {error:#}");
            cx.background_executor().timer(RETRY_DELAY).await;
            cx.update(|cx| allow_retry(generation, &batch, cx));
        }
    })
    .detach();
}

fn allow_retry(generation: u64, batch: &LinkBatch, cx: &mut App) {
    let store = cx.default_global::<LinkResolverStore>();
    if store.generation == generation {
        store.resolver.allow_retry(batch);
    }
}

fn apply(generation: u64, links: ResolvedLinks, cx: &mut App) {
    let store = cx.default_global::<LinkResolverStore>();
    if store.generation != generation {
        return;
    }
    let mut users = links.users;
    for post in links.posts {
        if let Some(author) = post.author {
            store.resolver.set_post_author(post.id, author.id.clone());
            users.push(author);
        }
    }
    let Some(state) = client_state_store::get(cx) else {
        return;
    };
    state.update(cx, |state, cx| {
        state.add_users(users);
        cx.notify();
    });
}
