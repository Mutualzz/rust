use std::collections::HashMap;

use gpui::{App, Global, Task};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::post_comments::{COMMENTS_PAGE_SIZE, PostCommentList, oldest_comment_id};
use mutualzz_client::posts::{FeedCursor, FeedVariant, Post, first_cursor, next_cursor};

#[derive(Default)]
pub struct FeedPages {
    pub ids: Vec<String>,
    pub next: Option<FeedCursor>,
    pub loading: bool,
    pub fetching_more: bool,
    pub loaded: bool,
    generation: usize,
}

#[derive(Default)]
pub struct PostStore {
    posts: HashMap<String, Post>,
    feeds: HashMap<FeedVariant, FeedPages>,
    statuses: HashMap<String, PostStatus>,
    comments: HashMap<String, PostComments>,
}

#[derive(Default)]
pub struct PostComments {
    pub list: PostCommentList,
    pub fetched: bool,
    pub loading: bool,
    pub loading_more: bool,
    pub has_more: bool,
}

impl Global for PostStore {}

pub fn init(cx: &mut App) {
    cx.set_global(PostStore::default());
}

pub fn post(post_id: &str, cx: &App) -> Option<Post> {
    cx.global::<PostStore>().posts.get(post_id).cloned()
}

pub fn feed(variant: FeedVariant, cx: &App) -> Option<&FeedPages> {
    cx.global::<PostStore>().feeds.get(&variant)
}

fn upsert(store: &mut PostStore, data: mutualzz_protocol::Post) -> String {
    let id = data.id.clone();
    match store.posts.get_mut(&id) {
        Some(existing) => existing.update(data),
        None => {
            store.posts.insert(id.clone(), Post::from_api(data));
        }
    }
    id
}

pub fn refresh_feed(variant: FeedVariant, rest: &RestClient, cx: &mut App) {
    let generation = {
        let store = cx.global_mut::<PostStore>();
        let pages = store.feeds.entry(variant).or_default();
        pages.generation += 1;
        pages.loading = !pages.loaded;
        pages.fetching_more = false;
        pages.generation
    };
    load_page(variant, first_cursor(variant), true, generation, rest, cx);
}

pub fn fetch_more(variant: FeedVariant, rest: &RestClient, cx: &mut App) {
    let (cursor, generation) = {
        let store = cx.global_mut::<PostStore>();
        let Some(pages) = store.feeds.get_mut(&variant) else {
            return;
        };
        if pages.loading || pages.fetching_more {
            return;
        }
        let Some(cursor) = pages.next.clone() else {
            return;
        };
        pages.fetching_more = true;
        (cursor, pages.generation)
    };
    cx.refresh_windows();
    load_page(variant, Some(cursor), false, generation, rest, cx);
}

fn load_page(
    variant: FeedVariant,
    cursor: Option<FeedCursor>,
    replace: bool,
    generation: usize,
    rest: &RestClient,
    cx: &mut App,
) {
    let rest = rest.clone();
    let request_cursor = cursor.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.feed_posts(variant, request_cursor.as_ref()).await
    });
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            let store = cx.global_mut::<PostStore>();
            let current_generation = store.feeds.get(&variant).map(|pages| pages.generation);
            if current_generation != Some(generation) {
                return;
            }
            let page_ids: Vec<String> = match result {
                Ok(posts) => posts.into_iter().map(|post| upsert(store, post)).collect(),
                Err(error) => {
                    eprintln!("failed to load the {} feed: {error:#}", variant.key());
                    Vec::new()
                }
            };
            let pages = store.feeds.entry(variant).or_default();
            pages.next = next_cursor(variant, cursor.as_ref(), &page_ids);
            if replace {
                pages.ids = page_ids;
            } else {
                pages.ids.extend(page_ids);
            }
            pages.loading = false;
            pages.fetching_more = false;
            pages.loaded = true;
            cx.refresh_windows();
        });
    })
    .detach();
}

#[derive(Clone, Copy)]
pub enum PostToggle {
    Like,
    Save,
    Share,
}

pub fn toggle(post_id: &str, toggle: PostToggle, rest: &RestClient, cx: &mut App) {
    let Some(was_active) = cx
        .global_mut::<PostStore>()
        .posts
        .get_mut(post_id)
        .map(|post| match toggle {
            PostToggle::Like => post.toggle_like(),
            PostToggle::Save => post.toggle_save(),
            PostToggle::Share => post.toggle_share(),
        })
    else {
        return;
    };
    cx.refresh_windows();
    let rest = rest.clone();
    let id = post_id.to_owned();
    let (reaction, create_with_post) = match toggle {
        PostToggle::Like => ("likes", false),
        PostToggle::Save => ("saves", false),
        PostToggle::Share => ("shares", true),
    };
    let request_id = id.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.set_post_reaction(&request_id, reaction, !was_active, create_with_post)
            .await
    });
    cx.spawn(async move |cx| {
        if request.await.is_ok() {
            return;
        }
        cx.update(|cx| {
            if let Some(post) = cx.global_mut::<PostStore>().posts.get_mut(&id) {
                match toggle {
                    PostToggle::Like => post.toggle_like(),
                    PostToggle::Save => post.toggle_save(),
                    PostToggle::Share => post.toggle_share(),
                };
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

pub const SCHEDULED_POSTS_QUERY: [&str; 2] = ["posts", "scheduled"];
const SCHEDULED_POSTS_STALE_TIME: std::time::Duration = std::time::Duration::from_secs(30);

fn store_scheduled_posts(posts: Vec<mutualzz_protocol::Post>, cx: &mut App) {
    let store = cx.global_mut::<PostStore>();
    for post in posts {
        upsert(store, post);
    }
}

pub fn ensure_scheduled_posts(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    crate::stores::query_client::ensure_finished_with_app(
        &mutualzz_client::query::QueryKey::new(SCHEDULED_POSTS_QUERY),
        mutualzz_client::query::QueryOptions {
            stale_time: SCHEDULED_POSTS_STALE_TIME,
            ..mutualzz_client::query::QueryOptions::default()
        },
        move |_cx| {
            let rest = rest.clone();
            async move { rest.scheduled_posts().await }
        },
        store_scheduled_posts,
        cx,
    );
}

pub fn scheduled_posts_loading(cx: &App) -> bool {
    let state = crate::stores::query_client::state(
        &mutualzz_client::query::QueryKey::new(SCHEDULED_POSTS_QUERY),
        cx,
    );
    state.is_loading()
}

pub fn scheduled_posts(cx: &App) -> Vec<Post> {
    let now = chrono::Utc::now();
    let mut posts: Vec<(chrono::DateTime<chrono::Utc>, Post)> = cx
        .global::<PostStore>()
        .posts
        .values()
        .filter_map(|post| {
            let scheduled_for =
                chrono::DateTime::parse_from_rfc3339(post.scheduled_for.as_deref()?)
                    .ok()?
                    .with_timezone(&chrono::Utc);
            (scheduled_for > now).then(|| (scheduled_for, post.clone()))
        })
        .collect();
    posts.sort_by_key(|(scheduled_for, _post)| *scheduled_for);
    posts
        .into_iter()
        .map(|(_scheduled_for, post)| post)
        .collect()
}

pub type ScheduleDone = Box<dyn FnOnce(bool, &mut App)>;

pub fn update_schedule(
    post_id: &str,
    scheduled_for: Option<String>,
    rest: &RestClient,
    on_done: ScheduleDone,
    cx: &mut App,
) {
    let rest = rest.clone();
    let id = post_id.to_owned();
    let request = Tokio::spawn_result(cx, async move {
        rest.update_post_schedule(&id, scheduled_for.as_deref())
            .await
    });
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            let succeeded = match result {
                Ok(post) => {
                    upsert(cx.global_mut::<PostStore>(), post);
                    true
                }
                Err(_) => false,
            };
            on_done(succeeded, cx);
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn delete(post_id: &str, rest: &RestClient, cx: &mut App) -> Task<bool> {
    let rest = rest.clone();
    let id = post_id.to_owned();
    let request_id = id.clone();
    let request = Tokio::spawn_result(cx, async move { rest.delete_post(&request_id).await });
    cx.spawn(async move |cx| {
        if request.await.is_err() {
            return false;
        }
        cx.update(|cx| {
            cx.global_mut::<PostStore>().posts.remove(&id);
            cx.refresh_windows();
        });
        true
    })
}

pub fn set_nsfw(post_id: &str, nsfw: bool, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_id = post_id.to_owned();
    let request = Tokio::spawn_result(
        cx,
        async move { rest.set_post_nsfw(&request_id, nsfw).await },
    );
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            match result {
                Ok(updated) => {
                    if let Some(post) = cx.global_mut::<PostStore>().posts.get_mut(&updated.id) {
                        post.update(updated);
                    }
                }
                Err(error) => {
                    crate::components::toast::show_error(mutualzz_client::rest_message(&error), cx)
                }
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

#[derive(Default, Clone, Copy)]
pub struct PostStatus {
    pub failed: bool,
}

pub fn post_status(post_id: &str, cx: &App) -> PostStatus {
    cx.global::<PostStore>()
        .statuses
        .get(post_id)
        .copied()
        .unwrap_or_default()
}

pub fn resolve(post_id: &str, rest: &RestClient, cx: &mut App) {
    cx.global_mut::<PostStore>()
        .statuses
        .insert(post_id.to_owned(), PostStatus { failed: false });
    let rest = rest.clone();
    let id = post_id.to_owned();
    let request_id = id.clone();
    let request = Tokio::spawn_result(cx, async move { rest.post(&request_id).await });
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            let store = cx.global_mut::<PostStore>();
            let failed = match result {
                Ok(post) => {
                    upsert(store, post);
                    false
                }
                Err(_) => true,
            };
            store.statuses.insert(id, PostStatus { failed });
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn comments<'app>(post_id: &str, cx: &'app App) -> Option<&'app PostComments> {
    cx.global::<PostStore>().comments.get(post_id)
}

pub fn ensure_comments(post_id: &str, rest: &RestClient, cx: &mut App) {
    let entry = cx
        .global_mut::<PostStore>()
        .comments
        .entry(post_id.to_owned())
        .or_default();
    if entry.fetched {
        entry.has_more = entry.list.count() >= COMMENTS_PAGE_SIZE;
        return;
    }
    if entry.loading {
        return;
    }
    entry.loading = true;
    load_comments(post_id, None, rest, cx);
}

pub fn load_more_comments(post_id: &str, rest: &RestClient, cx: &mut App) {
    let Some(entry) = cx.global_mut::<PostStore>().comments.get_mut(post_id) else {
        return;
    };
    let Some(before) = oldest_comment_id(entry.list.all()) else {
        return;
    };
    if entry.loading_more {
        return;
    }
    entry.loading_more = true;
    cx.refresh_windows();
    load_comments(post_id, Some(before), rest, cx);
}

fn load_comments(post_id: &str, before: Option<String>, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let id = post_id.to_owned();
    let request_id = id.clone();
    let request_before = before.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.post_comments(&request_id, request_before.as_deref(), COMMENTS_PAGE_SIZE)
            .await
    });
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            let entry = cx.global_mut::<PostStore>().comments.entry(id).or_default();
            if let Ok(batch) = result {
                entry.list.add_all(batch);
                if before.is_none() {
                    entry.fetched = true;
                }
                entry.has_more = entry.list.count() >= COMMENTS_PAGE_SIZE;
            }
            if before.is_some() {
                entry.loading_more = false;
            } else {
                entry.loading = false;
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn add_comment(
    post_id: &str,
    content: String,
    expression_ids: Vec<String>,
    replied_to_id: Option<String>,
    rest: &RestClient,
    cx: &mut App,
) -> gpui::Task<bool> {
    let rest = rest.clone();
    let id = post_id.to_owned();
    let request_id = id.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.create_post_comment(
            &request_id,
            &content,
            &expression_ids,
            replied_to_id.as_deref(),
        )
        .await
    });
    cx.spawn(async move |cx| {
        let Ok(created) = request.await else {
            return false;
        };
        cx.update(|cx| {
            let store = cx.global_mut::<PostStore>();
            store
                .comments
                .entry(id.clone())
                .or_default()
                .list
                .add(created);
            if let Some(post) = store.posts.get_mut(&id) {
                post.comment_count += 1;
            }
            cx.refresh_windows();
        });
        true
    })
}

pub fn delete_comment(
    post_id: &str,
    comment_id: &str,
    rest: &RestClient,
    cx: &mut App,
) -> Task<bool> {
    let rest = rest.clone();
    let id = post_id.to_owned();
    let target = comment_id.to_owned();
    let request_id = id.clone();
    let request_target = target.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.delete_post_comment(&request_id, &request_target).await
    });
    cx.spawn(async move |cx| {
        if request.await.is_err() {
            return false;
        }
        cx.update(|cx| {
            if let Some(entry) = cx.global_mut::<PostStore>().comments.get_mut(&id) {
                entry.list.delete(&target);
            }
            cx.refresh_windows();
        });
        true
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PostIdPayload {
    id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentDeletePayload {
    id: String,
    post_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EngagementPayload {
    post_id: String,
    user_id: String,
}

pub fn is_post_dispatch(name: &str) -> bool {
    name.starts_with("POST_")
}

pub fn apply_dispatch(
    name: &str,
    data: &serde_json::Value,
    account_id: Option<&str>,
    cx: &mut App,
) -> anyhow::Result<()> {
    let store = cx.global_mut::<PostStore>();
    match name {
        "POST_CREATE" => {
            let post: mutualzz_protocol::Post = serde_json::from_value(data.clone())?;
            store
                .posts
                .entry(post.id.clone())
                .or_insert_with(|| Post::from_api(post));
        }
        "POST_UPDATE" => {
            let post: mutualzz_protocol::Post = serde_json::from_value(data.clone())?;
            if let Some(existing) = store.posts.get_mut(&post.id) {
                existing.update(post);
            }
        }
        "POST_DELETE" => {
            let payload: PostIdPayload = serde_json::from_value(data.clone())?;
            store.posts.remove(&payload.id);
        }
        "POST_COMMENT_CREATE" => {
            let comment: mutualzz_protocol::PostComment = serde_json::from_value(data.clone())?;
            let Some(post) = store.posts.get_mut(&comment.post_id) else {
                return Ok(());
            };
            let comments = store.comments.entry(comment.post_id.clone()).or_default();
            let already_have = comments.list.has(&comment.id);
            comments.list.add(comment);
            if !already_have {
                post.bump_comment_count(true);
            }
        }
        "POST_COMMENT_UPDATE" => {
            let comment: mutualzz_protocol::PostComment = serde_json::from_value(data.clone())?;
            if !store.posts.contains_key(&comment.post_id) {
                return Ok(());
            }
            if let Some(comments) = store.comments.get_mut(&comment.post_id) {
                comments.list.update(comment);
            }
        }
        "POST_COMMENT_DELETE" => {
            let payload: CommentDeletePayload = serde_json::from_value(data.clone())?;
            let Some(post) = store.posts.get_mut(&payload.post_id) else {
                return Ok(());
            };
            if let Some(comments) = store.comments.get_mut(&payload.post_id) {
                if comments.list.has(&payload.id) {
                    post.bump_comment_count(false);
                }
                comments.list.remove(&payload.id);
            }
        }
        "POST_LIKE_ADD" | "POST_LIKE_REMOVE" | "POST_SHARE_ADD" | "POST_SHARE_REMOVE" => {
            let payload: EngagementPayload = serde_json::from_value(data.clone())?;
            if Some(payload.user_id.as_str()) == account_id {
                return Ok(());
            }
            let Some(post) = store.posts.get_mut(&payload.post_id) else {
                return Ok(());
            };
            let increase = name.ends_with("_ADD");
            if name.starts_with("POST_LIKE") {
                post.bump_like_count(increase);
            } else {
                post.bump_share_count(increase);
            }
        }
        _ => return Ok(()),
    }
    cx.refresh_windows();
    Ok(())
}

pub fn create_post(
    content: String,
    paths: Vec<std::path::PathBuf>,
    scheduled_for: Option<String>,
    expression_ids: Vec<String>,
    nsfw: bool,
    rest: &RestClient,
    cx: &mut App,
) -> gpui::Task<bool> {
    let rest = rest.clone();
    let request = Tokio::spawn_result(cx, async move {
        rest.create_post(
            &content,
            paths,
            scheduled_for.as_deref(),
            &expression_ids,
            nsfw,
        )
        .await
    });
    cx.spawn(async move |cx| {
        let Ok(created) = request.await else {
            return false;
        };
        cx.update(|cx| {
            cx.global_mut::<PostStore>()
                .posts
                .entry(created.id.clone())
                .or_insert_with(|| Post::from_api(created));
            cx.refresh_windows();
        });
        true
    })
}

pub fn embed_key(post_id: &str) -> mutualzz_client::query::QueryKey {
    mutualzz_client::query::QueryKey::new(["post-embed", post_id])
}

pub fn resolve_embed(post_id: &str, rest: &RestClient, cx: &mut App) {
    let key = embed_key(post_id);
    let post_id = post_id.to_owned();
    let rest = rest.clone();
    crate::stores::query_client::ensure_finished_with_app(
        &key,
        mutualzz_client::query::QueryOptions::default(),
        move |cx| {
            let cached = cx.global::<PostStore>().posts.contains_key(&post_id);
            let rest = rest.clone();
            let post_id = post_id.clone();
            async move {
                if cached {
                    Ok(None)
                } else {
                    rest.post(&post_id).await.map(Some)
                }
            }
        },
        |data: Option<mutualzz_protocol::Post>, cx| {
            if let Some(data) = data {
                upsert(cx.global_mut::<PostStore>(), data);
            }
        },
        cx,
    );
}
