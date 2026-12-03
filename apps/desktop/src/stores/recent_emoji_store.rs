use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "recent_emoji_store.json";
const MAX_RECENT: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentEmoji {
    #[serde(default)]
    pub unified: String,
    #[serde(default)]
    pub skin_tone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<RecentCustomEmoji>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentCustomEmoji {
    pub id: String,
    pub name: String,
    pub url: String,
    pub animated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentEmojiStore {
    pub recents: Vec<RecentEmoji>,
}

impl Global for RecentEmojiStore {}

impl RecentEmojiStore {
    pub fn add_standard(&mut self, unified: &str, skin_tone: Option<&str>) {
        self.recents.retain(|recent| {
            !(recent.custom.is_none()
                && recent.unified == unified
                && recent.skin_tone.as_deref() == skin_tone)
        });
        self.recents.insert(
            0,
            RecentEmoji {
                unified: unified.to_owned(),
                skin_tone: skin_tone.map(str::to_owned),
                custom: None,
            },
        );
        self.recents.truncate(MAX_RECENT);
        persisted::save(STORE_FILE, self);
    }

    pub fn add_custom(&mut self, id: &str, name: &str, url: &str, animated: bool) {
        self.recents
            .retain(|recent| recent.custom.as_ref().is_none_or(|custom| custom.id != id));
        self.recents.insert(
            0,
            RecentEmoji {
                unified: String::new(),
                skin_tone: None,
                custom: Some(RecentCustomEmoji {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    url: url.to_owned(),
                    animated,
                }),
            },
        );
        self.recents.truncate(MAX_RECENT);
        persisted::save(STORE_FILE, self);
    }

    pub fn clear(&mut self) {
        self.recents.clear();
        persisted::save(STORE_FILE, self);
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(persisted::load::<RecentEmojiStore>(STORE_FILE));
}
