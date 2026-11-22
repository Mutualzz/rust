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
