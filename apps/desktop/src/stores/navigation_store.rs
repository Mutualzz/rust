use gpui::{App, Global};
use mutualzz_client::navigation::NavigationHistory;

use super::persisted;

pub const STORE_FILE: &str = "navigation_store.json";

pub struct NavigationStore {
    pub history: NavigationHistory,
}

impl Global for NavigationStore {}

fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl NavigationStore {
    fn save(&self) {
        persisted::save(STORE_FILE, &self.history);
    }

    pub fn record(&mut self, path: &str) {
        self.history.record(path, now_millis());
        self.history.track_route(path);
        self.save();
    }

    pub fn replace_next_record(&mut self) {
        self.history.replace_next_record();
    }

    pub fn back(&mut self) -> Option<String> {
        let href = self.history.back();
        self.save();
        href
    }

    pub fn forward(&mut self) -> Option<String> {
        let href = self.history.forward();
        self.save();
        href
    }

    pub fn clear(&mut self) {
        self.history.clear();
        self.save();
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(NavigationStore {
        history: persisted::load(STORE_FILE),
    });
}
