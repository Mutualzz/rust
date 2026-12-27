use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "space_store.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpaceStore {
    pub most_recent_space_id: Option<String>,
}

impl Global for SpaceStore {}

impl SpaceStore {
    pub fn set_most_recent_space(&mut self, space_id: &str) {
        if self.most_recent_space_id.as_deref() == Some(space_id) {
            return;
        }
        self.most_recent_space_id = Some(space_id.to_owned());
        persisted::save(STORE_FILE, self);
    }

    pub fn clear(&mut self) {
        self.most_recent_space_id = None;
        persisted::save(STORE_FILE, self);
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(persisted::load::<SpaceStore>(STORE_FILE));
}
