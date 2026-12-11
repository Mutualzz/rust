use std::collections::HashMap;

use gpui::{App, Global};
use mutualzz_client::games::{
    CustomGame, GameCatalogEntry, GamePreference, RemoteGameCatalog, apply_catalog_overrides,
    build_catalog, fallback_catalog, is_full_exe_path, normalize_remote_entry,
};
use serde::{Deserialize, Serialize};

use super::persisted;

const CATALOG_FILE: &str = "remote_game_catalog.json";
pub const CUSTOM_GAMES_FILE: &str = "custom_game_catalog.json";
pub const PREFERENCES_FILE: &str = "game_preferences.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CachedCatalog {
    updated_at: i64,
    games: Vec<GameCatalogEntry>,
}

pub struct GameStore {
    official: Vec<GameCatalogEntry>,
    custom: Vec<CustomGame>,
    preferences: HashMap<String, GamePreference>,
}

impl Global for GameStore {}

pub struct PlayedUpdate {
    pub id: String,
    pub exe_path: Option<String>,
}

impl GameStore {
    pub fn catalog(&self) -> Vec<GameCatalogEntry> {
        build_catalog(&self.official, &self.custom)
    }

    pub fn official_by_id(&self, game_id: &str) -> Option<&GameCatalogEntry> {
        let key = game_id.trim();
        (!key.is_empty())
            .then(|| self.official.iter().find(|entry| entry.id == key))
            .flatten()
    }

    pub fn official_by_name(&self, name: &str) -> Option<&GameCatalogEntry> {
        let key = name.trim().to_lowercase();
        (!key.is_empty())
            .then(|| {
                self.official
                    .iter()
                    .find(|entry| entry.name.trim().to_lowercase() == key)
            })
            .flatten()
    }

    pub fn custom_by_id(&self, game_id: &str) -> Option<&CustomGame> {
        self.custom.iter().find(|game| game.id == game_id.trim())
    }

    pub fn custom_by_name(&self, name: &str) -> Option<&CustomGame> {
        let key = name.trim().to_lowercase();
        self.custom
            .iter()
            .find(|game| game.name.trim().to_lowercase() == key)
    }

    pub fn icon_image_id(&self, game_id: &str) -> Option<String> {
        let preference = self.preferences.get(game_id)?;
        preference
            .icon_image_id
            .clone()
            .or_else(|| preference.cover_image_id.clone())
    }

    pub fn official(&self) -> &[GameCatalogEntry] {
        &self.official
    }

    pub fn custom(&self) -> &[CustomGame] {
        &self.custom
    }

    pub fn preference(&self, game_id: &str) -> GamePreference {
        self.preferences.get(game_id).cloned().unwrap_or_default()
    }

    fn save_custom(&self) {
        persisted::save(CUSTOM_GAMES_FILE, &self.custom);
    }

    pub fn add_custom_game(&mut self, name: &str, exe: &str) -> Option<CustomGame> {
        let name = name.trim();
        let exe = exe.trim().to_lowercase();
        if name.is_empty()
            || exe.is_empty()
            || mutualzz_client::games::registry::is_official_exe(&self.official, &exe)
        {
            return None;
        }
        let now = chrono::Utc::now().timestamp_millis();
        let game = CustomGame {
            id: mutualzz_client::games::registry::custom_game_id(name, now),
            name: name.to_owned(),
            exes: vec![exe],
            created_at: now,
        };
        self.custom.retain(|existing| existing.id != game.id);
        self.custom.push(game.clone());
        self.save_custom();
        Some(game)
    }

    pub fn remove_custom_game(&mut self, game_id: &str) {
        self.custom.retain(|game| game.id != game_id);
        self.save_custom();
    }

    pub fn rename_custom_game(&mut self, game_id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        for game in &mut self.custom {
            if game.id == game_id {
                game.name = name.to_owned();
            }
        }
        self.save_custom();
    }

    pub fn set_share(&mut self, game_id: &str, share: bool) {
        self.preferences
            .entry(game_id.to_owned())
            .or_default()
            .share = share;
        persisted::save(PREFERENCES_FILE, &self.preferences);
    }

    pub fn set_overlay(&mut self, game_id: &str, overlay: bool) {
        self.preferences
            .entry(game_id.to_owned())
            .or_default()
            .overlay = overlay;
        persisted::save(PREFERENCES_FILE, &self.preferences);
    }

    pub fn is_overlay_enabled(&self, game_id: &str) -> bool {
        self.preferences
            .get(game_id)
            .is_none_or(|preference| preference.overlay)
    }

    pub fn set_icon_image_id(&mut self, game_id: &str, image_id: &str) {
        let preference = self.preferences.entry(game_id.to_owned()).or_default();
        preference.icon_image_id = Some(image_id.trim().to_owned()).filter(|id| !id.is_empty());
        preference.cover_image_id = None;
        persisted::save(PREFERENCES_FILE, &self.preferences);
    }

    pub fn is_shared(&self, game_id: &str) -> bool {
        self.preferences
            .get(game_id)
            .is_none_or(|preference| preference.share)
    }

    pub fn set_remote_catalog(&mut self, payload: RemoteGameCatalog) {
        let games: Vec<GameCatalogEntry> = payload
            .games
            .iter()
            .filter_map(normalize_remote_entry)
            .collect();
        if games.is_empty() {
            return;
        }
        let updated_at = payload
            .updated_at
            .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
        persisted::save(
            CATALOG_FILE,
            &CachedCatalog {
                updated_at,
                games: games.clone(),
            },
        );
        self.official = apply_catalog_overrides(games);
    }

    pub fn touch_played(&mut self, updates: Vec<PlayedUpdate>) {
        if updates.is_empty() {
            return;
        }
        let now = chrono::Utc::now().timestamp_millis();
        for update in updates {
            let preference = self.preferences.entry(update.id).or_default();
            preference.last_played_at = Some(now);
            if is_full_exe_path(update.exe_path.as_deref()) {
                preference.last_exe_path = update.exe_path.map(|path| path.trim().to_owned());
            }
        }
        persisted::save(PREFERENCES_FILE, &self.preferences);
    }
}

pub fn init(cx: &mut App) {
    let cached = persisted::load::<CachedCatalog>(CATALOG_FILE);
    let official = if cached.games.is_empty() {
        fallback_catalog()
    } else {
        cached.games
    };
    cx.set_global(GameStore {
        official: apply_catalog_overrides(official),
        custom: persisted::load(CUSTOM_GAMES_FILE),
        preferences: persisted::load(PREFERENCES_FILE),
    });
}
