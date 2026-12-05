use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, Global, Task};
use gpui_tokio::Tokio;
use mutualzz_client::query::{
    FetchFailure, QueryCache, QueryData, QueryKey, QueryOptions, QueryState,
};
use tokio::sync::oneshot;

const GC_INTERVAL: Duration = Duration::from_secs(60);

type Finish = Box<dyn FnOnce(&mut App) -> QueryData + Send>;
type Fetcher = Rc<dyn Fn(&mut App) -> Task<anyhow::Result<Finish>>>;

pub struct QueryClient {
    cache: QueryCache,
    fetchers: HashMap<QueryKey, Fetcher>,
    waiters: HashMap<QueryKey, Vec<oneshot::Sender<()>>>,
    _gc: Option<Task<()>>,
}

impl Global for QueryClient {}

pub fn init(cx: &mut App) {
    cx.set_global(QueryClient {
        cache: QueryCache::default(),
        fetchers: HashMap::new(),
        waiters: HashMap::new(),
        _gc: None,
    });
    let gc = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(GC_INTERVAL).await;
            cx.update(|cx| {
                let client = cx.global_mut::<QueryClient>();
                client.cache.collect_garbage(Instant::now());
                let cache = &client.cache;
                client
                    .fetchers
                    .retain(|key, _fetcher| cache.state(key) != QueryState::default());
            });
        }
    });
    cx.global_mut::<QueryClient>()._gc = Some(gc);
}

pub fn ensure<T, Fetch, Request>(key: &QueryKey, options: QueryOptions, fetch: Fetch, cx: &mut App)
where
    T: Send + Sync + 'static,
    Fetch: Fn() -> Request + 'static,
    Request: Future<Output = anyhow::Result<T>> + Send + 'static,
{
    ensure_finished(key, options, fetch, |data, _cx| data, cx);
}

pub fn ensure_finished<Raw, T, Fetch, Request, Complete>(
    key: &QueryKey,
    options: QueryOptions,
    fetch: Fetch,
    complete: Complete,
    cx: &mut App,
) where
    Raw: Send + 'static,
    T: Send + Sync + 'static,
    Fetch: Fn() -> Request + 'static,
    Request: Future<Output = anyhow::Result<Raw>> + Send + 'static,
    Complete: Fn(Raw, &mut App) -> T + Send + Sync + Copy + 'static,
{
    ensure_finished_with_app(key, options, move |_cx| fetch(), complete, cx);
}

pub fn ensure_finished_with_app<Raw, T, Fetch, Request, Complete>(
    key: &QueryKey,
    options: QueryOptions,
    fetch: Fetch,
    complete: Complete,
    cx: &mut App,
) where
    Raw: Send + 'static,
    T: Send + Sync + 'static,
    Fetch: Fn(&mut App) -> Request + 'static,
    Request: Future<Output = anyhow::Result<Raw>> + Send + 'static,
    Complete: Fn(Raw, &mut App) -> T + Send + Sync + Copy + 'static,
{
    let Some(generation) =
        cx.global_mut::<QueryClient>()
            .cache
            .begin_fetch_if_needed(key, options, Instant::now())
    else {
        return;
    };
    let fetcher: Fetcher = Rc::new(move |cx| {
        let request = fetch(cx);
        Tokio::spawn_result(cx, async move {
            let raw = request.await?;
            Ok(Box::new(move |cx: &mut App| Arc::new(complete(raw, cx)) as QueryData) as Finish)
        })
    });
    cx.global_mut::<QueryClient>()
        .fetchers
        .insert(key.clone(), fetcher);
    run(key.clone(), generation, 1, cx);
}

pub fn ensure_task<T, Fetch>(key: &QueryKey, options: QueryOptions, fetch: Fetch, cx: &mut App)
where
    T: Send + Sync + 'static,
    Fetch: Fn(&mut App) -> Task<anyhow::Result<T>> + 'static,
{
    let Some(generation) =
        cx.global_mut::<QueryClient>()
            .cache
            .begin_fetch_if_needed(key, options, Instant::now())
    else {
        return;
    };
    let fetcher: Fetcher = Rc::new(move |cx| {
        let request = fetch(cx);
        cx.spawn(async move |_cx| {
            let data = request.await?;
            Ok(Box::new(move |_cx: &mut App| Arc::new(data) as QueryData) as Finish)
        })
    });
    cx.global_mut::<QueryClient>()
        .fetchers
        .insert(key.clone(), fetcher);
    run(key.clone(), generation, 1, cx);
}

fn notify_settled(key: &QueryKey, cx: &mut App) {
    let waiters = cx
        .global_mut::<QueryClient>()
        .waiters
        .remove(key)
        .unwrap_or_default();
    for waiter in waiters {
        let _ = waiter.send(());
    }
}

pub fn fetch_query<T, Fetch, Request>(
    key: &QueryKey,
    options: QueryOptions,
    fetch: Fetch,
    cx: &mut App,
) -> Task<()>
where
    T: Send + Sync + 'static,
    Fetch: Fn() -> Request + 'static,
    Request: Future<Output = anyhow::Result<T>> + Send + 'static,
{
    ensure(key, options, fetch, cx);
    let client = cx.global_mut::<QueryClient>();
    if !client.cache.state(key).is_fetching {
        return Task::ready(());
    }
    let (sender, receiver) = oneshot::channel();
    client.waiters.entry(key.clone()).or_default().push(sender);
    cx.background_executor().spawn(async move {
        let _ = receiver.await;
    })
}

fn run(key: QueryKey, generation: u64, attempt: u32, cx: &mut App) {
    let Some(fetcher) = cx.global::<QueryClient>().fetchers.get(&key).cloned() else {
        return;
    };
    let request = fetcher(cx);
    cx.spawn(async move |cx| {
        let result = request.await;
        let retry = cx.update(|cx| {
            let retry = match result {
                Ok(finish) => {
                    let data = finish(cx);
                    cx.global_mut::<QueryClient>().cache.finish_success(
                        &key,
                        generation,
                        data,
                        Instant::now(),
                    );
                    None
                }
                Err(error) => match cx.global_mut::<QueryClient>().cache.finish_error(
                    &key,
                    generation,
                    format!("{error:#}"),
                    attempt,
                    Instant::now(),
                ) {
                    FetchFailure::RetryAfter(delay) => Some(delay),
                    FetchFailure::GiveUp => None,
                },
            };
            if retry.is_none() && !state(&key, cx).is_fetching {
                notify_settled(&key, cx);
            }
            cx.refresh_windows();
            retry
        });
        if let Some(delay) = retry {
            cx.background_executor().timer(delay).await;
            cx.update(|cx| run(key, generation, attempt + 1, cx));
        }
    })
    .detach();
}

pub fn data<'app, T: 'static>(key: &QueryKey, cx: &'app App) -> Option<&'app T> {
    cx.global::<QueryClient>()
        .cache
        .data_ref::<T>(key, Instant::now())
}

pub fn data_with_prefix<'app, T: 'static>(prefix: &[&str], cx: &'app App) -> Vec<&'app T> {
    cx.global::<QueryClient>()
        .cache
        .data_with_prefix::<T>(prefix)
}

pub fn state(key: &QueryKey, cx: &App) -> QueryState {
    cx.global::<QueryClient>().cache.state(key)
}

pub fn set_data<T: Send + Sync + 'static>(
    key: &QueryKey,
    data: T,
    options: QueryOptions,
    cx: &mut App,
) {
    cx.global_mut::<QueryClient>()
        .cache
        .set_data(key, Arc::new(data), options, Instant::now());
    cx.refresh_windows();
}

pub fn update_data<T: Clone + Send + Sync + 'static>(
    key: &QueryKey,
    update: impl FnOnce(&mut T),
    cx: &mut App,
) {
    let client = cx.global_mut::<QueryClient>();
    let Some(mut data) = client.cache.data_ref::<T>(key, Instant::now()).cloned() else {
        return;
    };
    update(&mut data);
    client
        .cache
        .replace_data(key, Arc::new(data), Instant::now());
    cx.refresh_windows();
}

pub fn invalidate(prefix: &[&str], cx: &mut App) {
    let keys = cx.global_mut::<QueryClient>().cache.invalidate(prefix);
    for key in keys {
        let client = cx.global_mut::<QueryClient>();
        if !client.fetchers.contains_key(&key) {
            continue;
        }
        if let Some(generation) = client.cache.begin_invalidated_refetch(&key) {
            run(key, generation, 1, cx);
        }
    }
}

pub fn cancel_refetch(key: &QueryKey, cx: &mut App) {
    cx.global_mut::<QueryClient>().cache.cancel_refetch(key);
    notify_settled(key, cx);
}

pub fn refetch(key: &QueryKey, cx: &mut App) {
    let client = cx.global_mut::<QueryClient>();
    if !client.fetchers.contains_key(key) {
        return;
    }
    if let Some(generation) = client.cache.begin_refetch(key) {
        run(key.clone(), generation, 1, cx);
    }
}

pub fn refetch_stale_used_since(used_since: Instant, cx: &mut App) {
    let keys = cx
        .global::<QueryClient>()
        .cache
        .stale_keys_used_since(used_since, Instant::now());
    for key in keys {
        let client = cx.global_mut::<QueryClient>();
        if !client.fetchers.contains_key(&key) {
            continue;
        }
        if let Some(generation) = client.cache.begin_refetch(&key) {
            run(key, generation, 1, cx);
        }
    }
}

pub fn remove(prefix: &[&str], cx: &mut App) {
    let client = cx.global_mut::<QueryClient>();
    for key in client.cache.remove(prefix) {
        client.fetchers.remove(&key);
        client.waiters.remove(&key);
    }
    cx.refresh_windows();
}

pub fn clear(cx: &mut App) {
    let client = cx.global_mut::<QueryClient>();
    client.cache.clear();
    client.fetchers.clear();
    client.waiters.clear();
}
