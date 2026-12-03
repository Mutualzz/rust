use std::collections::{HashMap, HashSet};

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "channel_store.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChannelStore {
    pub collapsed_categories: HashMap<String, HashSet<String>>,
}

impl Global for ChannelStore {}

impl ChannelStore {
    fn toggle_category(&mut self, space_id: &str, category_id: &str) {
        let space_collapsed = self
            .collapsed_categories
            .entry(space_id.to_owned())
            .or_default();
        if !space_collapsed.remove(category_id) {
            space_collapsed.insert(category_id.to_owned());
        }
    }

    pub fn toggle_category_collapse(&mut self, space_id: &str, category_id: &str) {
        self.toggle_category(space_id, category_id);
        persisted::save(STORE_FILE, self);
    }

    pub fn collapsed_categories(&self, space_id: &str) -> HashSet<String> {
        self.collapsed_categories
            .get(space_id)
            .cloned()
            .unwrap_or_default()
    }
}

impl ChannelStore {
    pub fn reset_collapsed_categories(&mut self) {
        self.collapsed_categories.clear();
        persisted::save(STORE_FILE, self);
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(persisted::load::<ChannelStore>(STORE_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_twice_restores_the_category() {
        let mut store = ChannelStore::default();
        store.toggle_category("space", "category");
        assert!(store.collapsed_categories("space").contains("category"));
        store.toggle_category("space", "category");
        assert!(!store.collapsed_categories("space").contains("category"));
    }
}
