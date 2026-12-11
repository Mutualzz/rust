use gpui::{App, Global};
use mutualzz_client::RestClient;

struct CurrentRestClient(RestClient);

impl Global for CurrentRestClient {}

pub fn set(rest: RestClient, cx: &mut App) {
    cx.set_global(CurrentRestClient(rest));
}

pub fn get(cx: &App) -> Option<RestClient> {
    cx.try_global::<CurrentRestClient>()
        .map(|current| current.0.clone())
}
