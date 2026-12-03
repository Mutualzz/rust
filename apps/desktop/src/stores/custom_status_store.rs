use gpui::{App, Global};
use mutualzz_client::custom_status::CustomStatusState;

use super::persisted;

pub const STORE_FILE: &str = "custom_status_store.json";

pub struct CustomStatusStore {
    pub state: CustomStatusState,
}

impl Global for CustomStatusStore {}

impl CustomStatusStore {
    pub fn update(&mut self, change: impl FnOnce(&mut CustomStatusState)) {
        change(&mut self.state);
        persisted::save(STORE_FILE, &self.state);
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(CustomStatusStore {
        state: persisted::load(STORE_FILE),
    });
}

pub fn state(cx: &App) -> &CustomStatusState {
    &cx.global::<CustomStatusStore>().state
}
