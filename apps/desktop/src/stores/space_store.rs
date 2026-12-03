use std::collections::HashMap;

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "space_store.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceSidebarTab {
    #[default]
    Channels,
    Bridges,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpaceStore {
    pub most_recent_space_id: Option<String>,
    pub sidebar_tab_by_space: HashMap<String, SpaceSidebarTab>,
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

    pub fn sidebar_tab(&self, space_id: &str) -> SpaceSidebarTab {
        self.sidebar_tab_by_space
            .get(space_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn set_sidebar_tab(&mut self, space_id: &str, tab: SpaceSidebarTab) {
        if self.sidebar_tab(space_id) == tab && self.sidebar_tab_by_space.contains_key(space_id) {
            return;
        }
        self.sidebar_tab_by_space.insert(space_id.to_owned(), tab);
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
