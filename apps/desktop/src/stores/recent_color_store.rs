use gpui::App;
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "recent_color_store.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentColorStore {
    pub colors: Vec<String>,
}

pub fn init(cx: &mut App) {
    let store = persisted::load::<RecentColorStore>(STORE_FILE);
    mutualzz_ui::set_recent_colors(store.colors, cx);
    mutualzz_ui::on_recent_colors_change(
        |colors, _cx| {
            persisted::save(
                STORE_FILE,
                &RecentColorStore {
                    colors: colors.to_vec(),
                },
            );
        },
        cx,
    );
}
