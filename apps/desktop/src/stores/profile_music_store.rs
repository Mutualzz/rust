use gpui::{App, Global};
use mutualzz_client::profile::music::{DEFAULT_PROFILE_MUSIC_VOLUME, clamp_volume_percent};
use serde::{Deserialize, Serialize};

use crate::stores::persisted;

pub const STORE_FILE: &str = "profile_music.json";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMusicStore {
    pub volume: u8,
}

impl Default for ProfileMusicStore {
    fn default() -> Self {
        Self {
            volume: DEFAULT_PROFILE_MUSIC_VOLUME,
        }
    }
}

impl Global for ProfileMusicStore {}

pub fn init(cx: &mut App) {
    let mut store: ProfileMusicStore = persisted::load(STORE_FILE);
    store.volume = store.volume.min(100);
    cx.set_global(store);
}

pub fn volume(cx: &App) -> u8 {
    cx.global::<ProfileMusicStore>().volume
}

pub fn set_volume(percent: f32, cx: &mut App) -> u8 {
    let volume = clamp_volume_percent(percent);
    let store = cx.global_mut::<ProfileMusicStore>();
    store.volume = volume;
    persisted::save(STORE_FILE, &*store);
    volume
}
