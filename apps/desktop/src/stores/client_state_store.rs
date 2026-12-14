use gpui::{App, Entity, Global};
use mutualzz_client::ClientState;

struct CurrentClientState(Entity<ClientState>);

impl Global for CurrentClientState {}

pub fn set(state: Entity<ClientState>, cx: &mut App) {
    cx.set_global(CurrentClientState(state));
}

pub fn get(cx: &App) -> Option<Entity<ClientState>> {
    cx.try_global::<CurrentClientState>()
        .map(|current| current.0.clone())
}

pub fn nsfw_enabled(cx: &App) -> bool {
    get(cx).is_some_and(|state| state.read(cx).nsfw_enabled)
}

pub fn channel_is_nsfw(channel_id: &str, cx: &App) -> bool {
    get(cx).is_some_and(|state| state.read(cx).channel_is_nsfw(channel_id))
}
