use gpui::{App, BorrowAppContext};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};

use crate::stores::game_store::GameStore;
use crate::stores::query_client;

fn game_icon_key(name: &str) -> QueryKey {
    QueryKey::new(["game-icon", name])
}

pub fn peek(name: &str, cx: &App) -> Option<String> {
    query_client::data::<Option<String>>(&game_icon_key(name.trim()), cx)
        .cloned()
        .flatten()
}

pub fn request(name: &str, rest: &RestClient, cx: &mut App) {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return;
    }
    let rest = rest.clone();
    let lookup_name = name.clone();
    query_client::ensure_finished(
        &game_icon_key(&name),
        QueryOptions::once(),
        move || {
            let rest = rest.clone();
            let lookup_name = lookup_name.clone();
            async move {
                let icon = rest.game_icon(&lookup_name).await.ok().flatten();
                Ok((lookup_name, icon))
            }
        },
        |(lookup_name, icon), cx| {
            let icon = icon?;
            let custom_id = cx
                .global::<GameStore>()
                .custom_by_name(&lookup_name)
                .map(|game| game.id.clone());
            if let Some(custom_id) = custom_id {
                let image_id = icon.icon_image_id.clone();
                cx.update_global::<GameStore, _>(|store, _cx| {
                    store.set_icon_image_id(&custom_id, &image_id)
                });
            }
            Some(icon.icon_url)
        },
        cx,
    );
}
