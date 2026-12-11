use std::time::Instant;

use gpui::{App, Global};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::cosmetics::{COSMETIC_BATCH_DELAY, CosmeticCache};
use mutualzz_protocol::{
    ApiCosmetic, CosmeticDeletePayload, CosmeticKind, CosmeticSpec, EquippedCosmetics,
    resolve_equipped_cosmetic_id,
};

#[derive(Default)]
pub struct CosmeticStore {
    cache: CosmeticCache,
    flush_scheduled: bool,
}

impl Global for CosmeticStore {}

pub fn init(cx: &mut App) {
    cx.set_global(CosmeticStore::default());
}

pub fn clear(cx: &mut App) {
    if cx.has_global::<CosmeticStore>() {
        cx.set_global(CosmeticStore::default());
    }
}

pub fn peek(cosmetic_id: &str, cx: &App) -> Option<ApiCosmetic> {
    cx.try_global::<CosmeticStore>()?
        .cache
        .get(cosmetic_id)
        .cloned()
}

pub fn request(cosmetic_id: &str, rest: &RestClient, cx: &mut App) {
    if !cx.has_global::<CosmeticStore>() {
        return;
    }
    let store = cx.global_mut::<CosmeticStore>();
    if !store.cache.request(cosmetic_id, Instant::now()) || store.flush_scheduled {
        return;
    }
    store.flush_scheduled = true;
    schedule_flush(rest.clone(), cx);
}

pub fn get(cosmetic_id: &str, rest: &RestClient, cx: &mut App) -> Option<ApiCosmetic> {
    request(cosmetic_id, rest, cx);
    peek(cosmetic_id, cx)
}

pub fn equipped_spec(
    kind: CosmeticKind,
    user_cosmetics: Option<&EquippedCosmetics>,
    member_cosmetics: Option<&EquippedCosmetics>,
    rest: &RestClient,
    cx: &mut App,
) -> Option<CosmeticSpec> {
    let cosmetic_id = resolve_equipped_cosmetic_id(kind, user_cosmetics, member_cosmetics)?;
    get(&cosmetic_id, rest, cx).map(|cosmetic| cosmetic.spec)
}

pub fn upsert(cosmetic: ApiCosmetic, cx: &mut App) {
    if cx.has_global::<CosmeticStore>() {
        cx.global_mut::<CosmeticStore>()
            .cache
            .upsert(cosmetic, Instant::now());
        cx.refresh_windows();
    }
}

pub fn remove(cosmetic_id: &str, cx: &mut App) {
    if cx.has_global::<CosmeticStore>() {
        cx.global_mut::<CosmeticStore>()
            .cache
            .remove(cosmetic_id, Instant::now());
        cx.refresh_windows();
    }
}

pub fn is_cosmetic_dispatch(name: &str) -> bool {
    matches!(name, "COSMETIC_UPDATE" | "COSMETIC_DELETE")
}

pub fn apply_dispatch(name: &str, data: &serde_json::Value, cx: &mut App) -> anyhow::Result<()> {
    match name {
        "COSMETIC_UPDATE" => upsert(serde_json::from_value(data.clone())?, cx),
        "COSMETIC_DELETE" => {
            let payload: CosmeticDeletePayload = serde_json::from_value(data.clone())?;
            remove(&payload.id, cx);
        }
        _ => {}
    }
    Ok(())
}

fn schedule_flush(rest: RestClient, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(COSMETIC_BATCH_DELAY).await;
        cx.update(|cx| flush(rest, cx));
    })
    .detach();
}

fn flush(rest: RestClient, cx: &mut App) {
    if !cx.has_global::<CosmeticStore>() {
        return;
    }
    let store = cx.global_mut::<CosmeticStore>();
    store.flush_scheduled = false;
    let batch = store.cache.take_batch();
    if store.cache.has_pending() {
        store.flush_scheduled = true;
        schedule_flush(rest.clone(), cx);
    }
    if batch.is_empty() {
        return;
    }
    let request_batch = batch.clone();
    let request = Tokio::spawn_result(
        cx,
        async move { rest.cosmetics_by_id(&request_batch).await },
    );
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            if !cx.has_global::<CosmeticStore>() {
                return;
            }
            let store = cx.global_mut::<CosmeticStore>();
            match result {
                Ok(cosmetics) => store
                    .cache
                    .finish_success(&batch, cosmetics, Instant::now()),
                Err(error) => {
                    eprintln!("failed to load cosmetics: {error:#}");
                    store.cache.finish_error(&batch, Instant::now());
                }
            }
            cx.refresh_windows();
        });
    })
    .detach();
}
