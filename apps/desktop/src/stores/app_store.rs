use std::collections::BTreeMap;

use gpui::{App, Global};
use mutualzz_client::presence::MEDIA_APPS;
use mutualzz_client::voice::CallPlayerCorner;
use serde::{Deserialize, Serialize};

use super::persisted;
use crate::overlay::types::{
    MAX_OVERLAY_OPACITY_PERCENT, MIN_OVERLAY_OPACITY_PERCENT, OverlayPosition, OverlaySettings,
};

pub const STORE_FILE: &str = "app_store.json";
const DEFAULT_CHANNEL_LIST_WIDTH: f32 = 320.0;
const MIN_CHANNEL_LIST_WIDTH: f32 = 320.0;
const MAX_CHANNEL_LIST_WIDTH: f32 = 480.0;
const DEFAULT_IDLE_THRESHOLD_MS: u64 = 300_000;
const DEFAULT_DM_CALL_VIEW_HEIGHT: f32 = 260.0;
pub const MIN_DM_CALL_VIEW_HEIGHT: f32 = 200.0;
const MAX_DM_CALL_VIEW_HEIGHT: f32 = 560.0;
const DEFAULT_DM_CALL_VIDEO_HEIGHT: f32 = 480.0;
const MIN_DM_CALL_VIDEO_HEIGHT: f32 = 280.0;
const MAX_DM_CALL_VIDEO_HEIGHT: f32 = 1200.0;
pub const DEFAULT_VOICE_CHAT_WIDTH: f32 = 500.0;
const MIN_VOICE_CHAT_WIDTH: f32 = 380.0;
const MAX_VOICE_CHAT_WIDTH: f32 = 1000.0;
const DEFAULT_THREAD_PANEL_WIDTH: f32 = 440.0;
const MIN_THREAD_PANEL_WIDTH: f32 = 340.0;
const MAX_THREAD_PANEL_WIDTH: f32 = 900.0;
pub const DEFAULT_SCREEN_SHARE_QUALITY: &str = "720p30";
pub const SCREEN_SHARE_QUALITY_OPTIONS: [(&str, &str); 5] = [
    ("720p15", "settings:desktop.screenShareQuality720p15"),
    ("720p30", "settings:desktop.screenShareQuality720p30"),
    ("1080p30", "settings:desktop.screenShareQuality1080p30"),
    ("1080p60", "settings:desktop.screenShareQuality1080p60"),
    ("source", "settings:desktop.screenShareQualitySource"),
];
pub const DEFAULT_BADGE_COLOR: &str = "#e03131";
pub const BADGE_COLOR_PRESETS: [&str; 12] = [
    "#e03131", "#f03e3e", "#e64980", "#be4bdb", "#7950f2", "#4c6ef5", "#228be6", "#15aabf",
    "#12b886", "#40c057", "#fab005", "#fd7e14",
];
pub const SOUND_TOGGLES: [(&str, &str); 12] = [
    ("message", "settings:notifications.sounds.message"),
    (
        "call_incoming",
        "settings:notifications.sounds.call_incoming",
    ),
    (
        "call_outgoing",
        "settings:notifications.sounds.call_outgoing",
    ),
    ("call_connect", "settings:notifications.sounds.call_connect"),
    (
        "call_disconnect",
        "settings:notifications.sounds.call_disconnect",
    ),
    ("call_decline", "settings:notifications.sounds.call_decline"),
    ("user_join", "settings:notifications.sounds.user_join"),
    ("user_leave", "settings:notifications.sounds.user_leave"),
    ("mute", "settings:notifications.sounds.mute"),
    ("deafen", "settings:notifications.sounds.deafen"),
    ("ptt", "settings:notifications.sounds.ptt"),
    ("stream", "settings:notifications.sounds.stream"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppStore {
    pub member_list_visible: bool,
    pub channel_list_width: f32,
    pub dm_channel_list_width: f32,
    pub dont_show_link_warning: bool,
    pub confirm_deletes: bool,
    pub feed_sidebar_width: f32,
    pub desktop_notifications_enabled: bool,
    pub sounds_enabled: bool,
    pub sound_toggles: BTreeMap<String, bool>,
    pub idle_threshold_ms: u64,
    pub badge_color: String,
    pub screen_share_include_audio: bool,
    pub screen_share_quality: String,
    pub share_rpc_presence: bool,
    pub share_music_activity: bool,
    pub disabled_music_apps: Vec<String>,
    pub spellcheck_enabled: bool,
    pub keyboard_shortcuts: BTreeMap<String, String>,
    pub voice_shortcuts_work_everywhere: bool,
    pub overlay_settings: OverlaySettings,
    pub overlay_positions: BTreeMap<String, OverlayPosition>,
    pub overlay_pins: BTreeMap<String, bool>,
    pub overlay_opacities: BTreeMap<String, f32>,
    pub dm_call_view_height: f32,
    pub dm_call_video_height: f32,
    pub call_player_corner: CallPlayerCorner,
    pub voice_chat_width: f32,
    pub thread_panel_width: f32,
    pub onboarding_space_id: Option<String>,
    pub locale: Option<String>,
}

impl Default for AppStore {
    fn default() -> Self {
        Self {
            member_list_visible: true,
            channel_list_width: DEFAULT_CHANNEL_LIST_WIDTH,
            dm_channel_list_width: DEFAULT_CHANNEL_LIST_WIDTH,
            dont_show_link_warning: false,
            confirm_deletes: true,
            feed_sidebar_width: DEFAULT_CHANNEL_LIST_WIDTH,
            desktop_notifications_enabled: true,
            sounds_enabled: true,
            sound_toggles: BTreeMap::new(),
            idle_threshold_ms: DEFAULT_IDLE_THRESHOLD_MS,
            badge_color: DEFAULT_BADGE_COLOR.to_owned(),
            screen_share_include_audio: false,
            screen_share_quality: DEFAULT_SCREEN_SHARE_QUALITY.to_owned(),
            share_rpc_presence: true,
            share_music_activity: true,
            disabled_music_apps: Vec::new(),
            spellcheck_enabled: true,
            keyboard_shortcuts: BTreeMap::new(),
            voice_shortcuts_work_everywhere: false,
            overlay_settings: OverlaySettings::default(),
            overlay_positions: BTreeMap::new(),
            overlay_pins: BTreeMap::new(),
            overlay_opacities: BTreeMap::new(),
            dm_call_view_height: DEFAULT_DM_CALL_VIEW_HEIGHT,
            dm_call_video_height: DEFAULT_DM_CALL_VIDEO_HEIGHT,
            call_player_corner: CallPlayerCorner::default(),
            voice_chat_width: DEFAULT_VOICE_CHAT_WIDTH,
            thread_panel_width: DEFAULT_THREAD_PANEL_WIDTH,
            onboarding_space_id: None,
            locale: None,
        }
    }
}

impl Global for AppStore {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListColumn {
    Spaces,
    DirectMessages,
    Feed,
}

pub fn clamp_channel_list_width(width: f32) -> f32 {
    width.clamp(MIN_CHANNEL_LIST_WIDTH, MAX_CHANNEL_LIST_WIDTH)
}

impl AppStore {
    pub fn toggle_member_list(&mut self) {
        self.member_list_visible = !self.member_list_visible;
        self.save();
    }

    pub fn list_width(&self, column: ListColumn) -> f32 {
        match column {
            ListColumn::Spaces => self.channel_list_width,
            ListColumn::DirectMessages => self.dm_channel_list_width,
            ListColumn::Feed => self.feed_sidebar_width,
        }
    }

    pub fn set_list_width(&mut self, column: ListColumn, width: f32) {
        let width = clamp_channel_list_width(width);
        match column {
            ListColumn::Spaces => self.channel_list_width = width,
            ListColumn::DirectMessages => self.dm_channel_list_width = width,
            ListColumn::Feed => self.feed_sidebar_width = width,
        }
    }

    pub fn reset_list_width(&mut self, column: ListColumn) {
        self.set_list_width(column, DEFAULT_CHANNEL_LIST_WIDTH);
        self.save();
    }

    pub fn set_keyboard_shortcut(
        &mut self,
        id: mutualzz_client::keyboard_shortcuts::ShortcutId,
        hotkey: &str,
    ) {
        use mutualzz_client::keyboard_shortcuts::{current_platform, set_keyboard_shortcut};
        self.keyboard_shortcuts =
            set_keyboard_shortcut(&self.keyboard_shortcuts, id, hotkey, current_platform());
        self.save();
    }

    pub fn reset_keyboard_shortcut(&mut self, id: mutualzz_client::keyboard_shortcuts::ShortcutId) {
        use mutualzz_client::keyboard_shortcuts::{current_platform, reset_keyboard_shortcut};
        self.keyboard_shortcuts =
            reset_keyboard_shortcut(&self.keyboard_shortcuts, id, current_platform());
        self.save();
    }

    pub fn reset_keyboard_shortcuts(&mut self) {
        self.keyboard_shortcuts.clear();
        self.save();
    }

    pub fn set_member_list_visible(&mut self, visible: bool) {
        self.member_list_visible = visible;
        self.save();
    }

    pub fn set_locale(&mut self, locale: Option<String>) {
        if self.locale != locale {
            self.locale = locale;
            self.save();
        }
    }

    pub fn set_onboarding_space(&mut self, space_id: Option<String>) {
        if self.onboarding_space_id != space_id {
            self.onboarding_space_id = space_id;
            self.save();
        }
    }

    pub fn set_dont_show_link_warning(&mut self, value: bool) {
        self.dont_show_link_warning = value;
        self.save();
    }

    pub fn set_confirm_deletes(&mut self, value: bool) {
        self.confirm_deletes = value;
        self.save();
    }

    pub fn set_badge_color(&mut self, color: &str) {
        if self.badge_color != color {
            self.badge_color = color.to_owned();
            self.save();
        }
    }

    pub fn set_music_app_enabled(&mut self, application_id: &str, enabled: bool) {
        self.disabled_music_apps
            .retain(|disabled_id| disabled_id != application_id);
        if !enabled {
            self.disabled_music_apps.push(application_id.to_owned());
        }
        self.save();
    }

    pub fn set_all_music_apps_enabled(&mut self, enabled: bool) {
        self.disabled_music_apps = if enabled {
            Vec::new()
        } else {
            MEDIA_APPS
                .iter()
                .map(|(_name, application_id)| (*application_id).to_owned())
                .collect()
        };
        self.save();
    }

    pub fn set_voice_chat_width(&mut self, width: f32) {
        self.voice_chat_width = width.clamp(MIN_VOICE_CHAT_WIDTH, MAX_VOICE_CHAT_WIDTH);
    }

    pub fn reset_voice_chat_width(&mut self) {
        self.voice_chat_width = DEFAULT_VOICE_CHAT_WIDTH;
    }

    pub fn set_thread_panel_width(&mut self, width: f32) {
        self.thread_panel_width = width.clamp(MIN_THREAD_PANEL_WIDTH, MAX_THREAD_PANEL_WIDTH);
    }

    pub fn reset_thread_panel_width(&mut self) {
        self.thread_panel_width = DEFAULT_THREAD_PANEL_WIDTH;
    }

    pub fn dm_call_height(&self, has_video: bool) -> f32 {
        if has_video {
            self.dm_call_video_height
        } else {
            self.dm_call_view_height
        }
    }

    pub fn set_dm_call_height(&mut self, has_video: bool, height: f32) {
        if has_video {
            self.dm_call_video_height =
                height.clamp(MIN_DM_CALL_VIDEO_HEIGHT, MAX_DM_CALL_VIDEO_HEIGHT);
        } else {
            self.dm_call_view_height =
                height.clamp(MIN_DM_CALL_VIEW_HEIGHT, MAX_DM_CALL_VIEW_HEIGHT);
        }
    }

    pub fn set_voice_shortcuts_work_everywhere(&mut self, enabled: bool) {
        self.voice_shortcuts_work_everywhere = enabled;
        self.save();
    }

    pub fn update_overlay_settings(&mut self, change: impl FnOnce(&mut OverlaySettings)) {
        change(&mut self.overlay_settings);
        self.save();
    }

    pub fn overlay_position(&self, widget_id: &str, fallback: OverlayPosition) -> OverlayPosition {
        self.overlay_positions
            .get(widget_id)
            .copied()
            .map_or(fallback, OverlayPosition::clamped)
    }

    pub fn set_overlay_position(&mut self, widget_id: &str, position: OverlayPosition) {
        self.overlay_positions
            .insert(widget_id.to_owned(), position.clamped());
        self.save();
    }

    pub fn overlay_pinned(&self, widget_id: &str, fallback: bool) -> bool {
        self.overlay_pins
            .get(widget_id)
            .copied()
            .unwrap_or(fallback)
    }

    pub fn set_overlay_pinned(&mut self, widget_id: &str, pinned: bool) {
        self.overlay_pins.insert(widget_id.to_owned(), pinned);
        self.save();
    }

    pub fn overlay_opacity_percent(&self, widget_id: &str) -> f32 {
        self.overlay_opacities
            .get(widget_id)
            .copied()
            .filter(|percent| percent.is_finite() && *percent > 0.0)
            .map_or(MAX_OVERLAY_OPACITY_PERCENT, |percent| {
                percent.clamp(MIN_OVERLAY_OPACITY_PERCENT, MAX_OVERLAY_OPACITY_PERCENT)
            })
    }

    pub fn set_overlay_opacity_percent(&mut self, widget_id: &str, percent: f32) {
        self.overlay_opacities.insert(
            widget_id.to_owned(),
            percent.clamp(MIN_OVERLAY_OPACITY_PERCENT, MAX_OVERLAY_OPACITY_PERCENT),
        );
        self.save();
    }

    pub fn reset_overlay_widgets(&mut self) {
        self.overlay_positions.clear();
        self.overlay_pins.clear();
        self.overlay_opacities.clear();
        self.save();
    }

    pub fn toggle_spellcheck_enabled(&mut self) {
        self.spellcheck_enabled = !self.spellcheck_enabled;
        self.save();
    }

    pub fn set_sound_toggle(&mut self, toggle_id: &str, enabled: bool) {
        self.sound_toggles.insert(toggle_id.to_owned(), enabled);
        self.save();
    }

    pub fn reset_on_logout(&mut self) {
        self.keyboard_shortcuts.clear();
        self.voice_shortcuts_work_everywhere = false;
        self.overlay_settings = OverlaySettings::default();
        self.badge_color = DEFAULT_BADGE_COLOR.to_owned();
        self.member_list_visible = true;
        self.save();
    }

    pub fn save(&self) {
        persisted::save(STORE_FILE, self);
    }
}

pub fn init(cx: &mut App) {
    let mut store: AppStore = persisted::load(STORE_FILE);
    store.channel_list_width = clamp_channel_list_width(store.channel_list_width);
    store.dm_channel_list_width = clamp_channel_list_width(store.dm_channel_list_width);
    store.feed_sidebar_width = clamp_channel_list_width(store.feed_sidebar_width);
    store.set_thread_panel_width(store.thread_panel_width);
    store.keyboard_shortcuts =
        mutualzz_client::keyboard_shortcuts::prune_keyboard_shortcut_overrides(
            &store.keyboard_shortcuts,
            mutualzz_client::keyboard_shortcuts::current_platform(),
        );
    cx.set_global(store);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_is_clamped_like_electron() {
        assert_eq!(clamp_channel_list_width(100.0), 320.0);
        assert_eq!(clamp_channel_list_width(400.0), 400.0);
        assert_eq!(clamp_channel_list_width(900.0), 480.0);
    }

    #[test]
    fn missing_fields_fall_back_to_electron_defaults() {
        let store: AppStore = serde_json::from_str("{}").unwrap();
        assert!(store.member_list_visible);
        assert_eq!(store.channel_list_width, 320.0);
    }
}
