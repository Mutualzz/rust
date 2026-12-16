use std::collections::HashMap;

use gpui::App;
use mutualzz_client::custom_status::CustomStatusState;
use mutualzz_client::games::{CustomGame, GamePreference};
use mutualzz_client::inbox_mentions::MentionFilters;
use mutualzz_client::navigation::NavigationHistory;
use mutualzz_i18n::t;
use mutualzz_protocol::ApiTheme;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::components::toast;
use crate::main_process::{updater, windows};
use crate::stores::{
    account_settings_store, app_store, channel_store, custom_status_store, draft_store, game_store,
    inbox_store, navigation_store, persisted, profile_music_store, recent_color_store,
    recent_emoji_store, space_store, voice_store, zoom_store,
};

const HANDOFF_FILE: &str = "runtime-handoff.json";
const HANDOFF_SCHEMA_VERSION: u32 = 1;
const MAX_HANDOFF_BYTES: usize = 2 * 1024 * 1024;
const HANDOFF_VALUES_BUDGET_BYTES: usize = 1_800_000;
const SYSTEM_LOCALE: &str = "system";
const DEVICE_IDS_THAT_CARRY_OVER: [&str; 2] = ["default", "communications"];
const VOICE_STORE: &str = "VoiceStore";
const DRAFT_STORE: &str = "DraftStore";
const LOCALE_KEY: &str = "mutualzz.locale";
const PROFILE_MUSIC_VOLUME_KEY: &str = "mutualzz.profile-music-volume";
const GAME_PREFERENCES_KEY: &str = "mutualzz.gamePreferences";
const CUSTOM_GAME_CATALOG_KEY: &str = "mutualzz.customGameCatalog";
const RECENT_EMOJI_KEY: &str = "RecentEmojiStore";
const RECENT_COLORS_KEY: &str = "mz-recent-colors";
const MENTION_FILTERS_KEY: &str = "inbox:mentionFilters";

#[derive(Clone, Copy)]
enum FieldKind {
    String,
    Number,
    Boolean,
    Object,
    Array,
    NullableString,
    NullableObject,
}

impl FieldKind {
    fn matches(self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Number => value.is_number(),
            Self::Boolean => value.is_boolean(),
            Self::Object => value.is_object(),
            Self::Array => value.is_array(),
            Self::NullableString => value.is_null() || value.is_string(),
            Self::NullableObject => value.is_null() || value.is_object(),
        }
    }
}

struct StoreFields {
    store: &'static str,
    file: &'static str,
    fields: &'static [(&'static str, &'static str, FieldKind)],
}

const STORE_FIELDS: [StoreFields; 10] = [
    StoreFields {
        store: "AppStore",
        file: app_store::STORE_FILE,
        fields: &[
            (
                "dontShowLinkWarning",
                "dontShowLinkWarning",
                FieldKind::Boolean,
            ),
            ("channelListWidth", "channelListWidth", FieldKind::Number),
            (
                "dmChannelListWidth",
                "dmChannelListWidth",
                FieldKind::Number,
            ),
            ("feedSidebarWidth", "feedSidebarWidth", FieldKind::Number),
            ("confirmDeletes", "confirmDeletes", FieldKind::Boolean),
            ("badgeColor", "badgeColor", FieldKind::String),
            ("voiceChatWidth", "voiceChatWidth", FieldKind::Number),
            ("dmCallViewHeight", "dmCallViewHeight", FieldKind::Number),
            ("dmCallVideoHeight", "dmCallVideoHeight", FieldKind::Number),
            ("callPlayerCorner", "callPlayerCorner", FieldKind::String),
            ("keyboardShortcuts", "keyboardShortcuts", FieldKind::Object),
            ("overlaySettings", "overlaySettings", FieldKind::Object),
            (
                "voiceShortcutsWorkEverywhere",
                "voiceShortcutsWorkEverywhere",
                FieldKind::Boolean,
            ),
            (
                "onboardingSpaceId",
                "onboardingSpaceId",
                FieldKind::NullableString,
            ),
        ],
    },
    StoreFields {
        store: "AccountSettingsStore",
        file: app_store::STORE_FILE,
        fields: &[
            ("spellcheckEnabled", "spellcheckEnabled", FieldKind::Boolean),
            (
                "screenShareIncludeAudio",
                "screenShareIncludeAudio",
                FieldKind::Boolean,
            ),
            (
                "screenShareQuality",
                "screenShareQuality",
                FieldKind::String,
            ),
            ("idleThresholdMs", "idleThresholdMs", FieldKind::Number),
            ("shareRpcPresence", "shareRpcPresence", FieldKind::Boolean),
            (
                "shareMusicActivity",
                "shareMusicActivity",
                FieldKind::Boolean,
            ),
            ("disabledMusicApps", "disabledMusicApps", FieldKind::Array),
        ],
    },
    StoreFields {
        store: "AccountSettingsStore",
        file: account_settings_store::STORE_FILE,
        fields: &[
            ("voiceInputMode", "voiceInputMode", FieldKind::String),
            (
                "voiceInputSensitivity",
                "voiceInputSensitivity",
                FieldKind::Number,
            ),
            (
                "voiceInputSensitivityAuto",
                "voiceInputSensitivityAuto",
                FieldKind::Boolean,
            ),
            ("noiseSuppression", "noiseSuppression", FieldKind::Boolean),
            (
                "noiseSuppressionQuality",
                "noiseSuppressionQuality",
                FieldKind::String,
            ),
            ("microphoneVolume", "microphoneVolume", FieldKind::Number),
            ("speakerVolume", "speakerVolume", FieldKind::Number),
            ("pushToTalkKey", "pushToTalkKey", FieldKind::String),
        ],
    },
    StoreFields {
        store: "SpaceStore",
        file: space_store::STORE_FILE,
        fields: &[
            (
                "mostRecentSpaceId",
                "mostRecentSpaceId",
                FieldKind::NullableString,
            ),
            ("sidebarTabBySpace", "sidebarTabBySpace", FieldKind::Object),
        ],
    },
    StoreFields {
        store: "ChannelStore",
        file: channel_store::STORE_FILE,
        fields: &[(
            "collapsedCategories",
            "collapsedCategories",
            FieldKind::Object,
        )],
    },
    StoreFields {
        store: "NavigationStore",
        file: navigation_store::STORE_FILE,
        fields: &[("lastRoute", "lastRoute", FieldKind::NullableString)],
    },
    StoreFields {
        store: "CustomStatusStore",
        file: custom_status_store::STORE_FILE,
        fields: &[
            ("text", "text", FieldKind::String),
            ("emoji", "emoji", FieldKind::NullableObject),
            ("enabled", "enabled", FieldKind::Boolean),
            ("syncLyrics", "syncLyrics", FieldKind::Boolean),
            (
                "scheduledCustomStatus",
                "scheduledCustomStatus",
                FieldKind::NullableObject,
            ),
        ],
    },
    StoreFields {
        store: "SoundStore",
        file: app_store::STORE_FILE,
        fields: &[
            ("enabled", "soundsEnabled", FieldKind::Boolean),
            ("toggles", "soundToggles", FieldKind::Object),
        ],
    },
    StoreFields {
        store: "DesktopNotificationStore",
        file: app_store::STORE_FILE,
        fields: &[("enabled", "desktopNotificationsEnabled", FieldKind::Boolean)],
    },
    StoreFields {
        store: "VoiceStore",
        file: voice_store::STORE_FILE,
        fields: &[
            (
                "currentInputDeviceId",
                "currentInputDeviceId",
                FieldKind::String,
            ),
            (
                "currentOutputDeviceId",
                "currentOutputDeviceId",
                FieldKind::String,
            ),
            (
                "currentCameraDeviceId",
                "currentCameraDeviceId",
                FieldKind::String,
            ),
        ],
    },
];

#[derive(serde::Serialize)]
struct PendingRuntimeSwitch {
    runtime: &'static str,
    action: &'static str,
    pid: u32,
}

fn is_shared_device_id(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|device_id| DEVICE_IDS_THAT_CARRY_OVER.contains(&device_id))
}

fn load_file(file_name: &str) -> Value {
    persisted::load::<Value>(file_name)
}

fn load_object(file_name: &str) -> Map<String, Value> {
    match load_file(file_name) {
        Value::Object(object) => object,
        _ => Map::new(),
    }
}

fn object_entries_only(source: Option<&Value>) -> Map<String, Value> {
    source
        .and_then(Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter(|(_key, value)| value.is_object())
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn text_only_message_draft(draft: &Value) -> Option<Value> {
    let draft = draft.as_object()?;
    let content = draft.get("content").and_then(Value::as_str).unwrap_or("");
    let sticker_ids: Vec<Value> = draft
        .get("stickerIds")
        .and_then(Value::as_array)
        .map(|sticker_ids| {
            sticker_ids
                .iter()
                .filter(|sticker_id| sticker_id.is_string())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if content.is_empty() && sticker_ids.is_empty() {
        return None;
    }
    Some(json!({ "content": content, "stickerIds": sticker_ids }))
}

fn export_drafts() -> Map<String, Value> {
    let stored = load_object(draft_store::STORE_FILE);
    let messages: Map<String, Value> = stored
        .get("messages")
        .and_then(Value::as_object)
        .map(|messages| {
            messages
                .iter()
                .filter_map(|(key, draft)| Some((key.clone(), text_only_message_draft(draft)?)))
                .collect()
        })
        .unwrap_or_default();
    let themes = object_entries_only(stored.get("themes").and_then(|themes| themes.get("themes")));
    let avatars: Map<String, Value> = stored
        .get("avatars")
        .and_then(Value::as_array)
        .map(|avatars| {
            avatars
                .iter()
                .filter_map(|avatar| {
                    let id = avatar.get("id")?.as_str()?;
                    avatar.is_object().then(|| (id.to_owned(), avatar.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut drafts = Map::new();
    drafts.insert("messages".to_owned(), Value::Object(messages));
    drafts.insert("themes".to_owned(), Value::Object(themes));
    drafts.insert("avatars".to_owned(), Value::Object(avatars));
    drafts
}

fn electron_recent_emoji(recent: &Value) -> Option<Value> {
    if let Some(custom) = recent.get("custom").filter(|custom| custom.is_object()) {
        return Some(json!({
            "type": "custom",
            "id": custom.get("id")?.as_str()?,
            "name": custom.get("name")?.as_str()?,
            "url": custom.get("url")?.as_str()?,
            "animated": custom.get("animated").and_then(Value::as_bool).unwrap_or(false),
        }));
    }
    Some(json!({
        "type": "standard",
        "unified": recent.get("unified")?.as_str()?,
        "skinTone": recent.get("skinTone").and_then(Value::as_str),
    }))
}

fn export_recent_emojis() -> Option<Value> {
    let recents = load_file(recent_emoji_store::STORE_FILE);
    let recents = recents.get("recents")?.as_array()?;
    Some(Value::Array(
        recents.iter().filter_map(electron_recent_emoji).collect(),
    ))
}

fn recent_color_list(colors: &Value) -> Option<Vec<String>> {
    let colors: Vec<String> = colors
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Some(mutualzz_ui_core::merge_recent_colors(&[], &colors))
}

fn export_recent_colors() -> Option<Value> {
    let colors = recent_color_list(load_file(recent_color_store::STORE_FILE).get("colors")?)?;
    Some(json!(colors))
}

fn values_size(values: &Map<String, Value>) -> usize {
    serde_json::to_vec(values).map_or(usize::MAX, |bytes| bytes.len())
}

pub fn export_handoff_values() -> Map<String, Value> {
    let mut files: HashMap<&str, Map<String, Value>> = HashMap::new();
    let mut values = Map::new();

    for group in &STORE_FIELDS {
        let file = files
            .entry(group.file)
            .or_insert_with(|| load_object(group.file));
        for (field, source_field, kind) in group.fields {
            let Some(value) = file.get(*source_field).filter(|value| kind.matches(value)) else {
                continue;
            };
            if group.store == VOICE_STORE && !is_shared_device_id(value) {
                continue;
            }
            if let Value::Object(store) = values
                .entry(group.store)
                .or_insert_with(|| Value::Object(Map::new()))
            {
                store.insert((*field).to_owned(), value.clone());
            }
        }
    }

    values.insert(DRAFT_STORE.to_owned(), Value::Object(export_drafts()));

    let locale = files
        .get(app_store::STORE_FILE)
        .and_then(|app| app.get("locale"))
        .and_then(Value::as_str)
        .unwrap_or(SYSTEM_LOCALE);
    values.insert(LOCALE_KEY.to_owned(), Value::from(locale));

    if let Some(volume) = load_file(profile_music_store::STORE_FILE)
        .get("volume")
        .filter(|volume| volume.is_number())
    {
        values.insert(PROFILE_MUSIC_VOLUME_KEY.to_owned(), volume.clone());
    }

    let game_preferences = load_file(game_store::PREFERENCES_FILE);
    if game_preferences.is_object() {
        values.insert(GAME_PREFERENCES_KEY.to_owned(), game_preferences);
    }
    let custom_games = load_file(game_store::CUSTOM_GAMES_FILE);
    if custom_games.is_array() {
        values.insert(CUSTOM_GAME_CATALOG_KEY.to_owned(), custom_games);
    }
    if let Some(recent_emojis) = export_recent_emojis() {
        values.insert(RECENT_EMOJI_KEY.to_owned(), recent_emojis);
    }
    if let Some(recent_colors) = export_recent_colors() {
        values.insert(RECENT_COLORS_KEY.to_owned(), recent_colors);
    }
    let mention_filters = load_file(inbox_store::MENTION_FILTERS_FILE);
    if mention_filters.is_object() {
        values.insert(MENTION_FILTERS_KEY.to_owned(), mention_filters);
    }

    if values_size(&values) > HANDOFF_VALUES_BUDGET_BYTES
        && let Some(Value::Object(drafts)) = values.get_mut(DRAFT_STORE)
    {
        drafts.insert("avatars".to_owned(), Value::Object(Map::new()));
    }

    values
}

fn handoff_document() -> anyhow::Result<Vec<u8>> {
    let zoom_level = load_file(zoom_store::STORE_FILE)
        .get("level")
        .filter(|level| level.is_number())
        .cloned()
        .unwrap_or(Value::Null);
    let handoff = serde_json::to_vec(&json!({
        "schemaVersion": HANDOFF_SCHEMA_VERSION,
        "writtenAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "from": { "runtime": "rust", "version": updater::installed_app_version() },
        "to": "electron",
        "values": export_handoff_values(),
        "main": { "zoomLevel": zoom_level },
    }))?;
    if handoff.len() > MAX_HANDOFF_BYTES {
        anyhow::bail!("Handoff is too large");
    }
    Ok(handoff)
}

pub fn can_switch_to_classic() -> bool {
    !cfg!(debug_assertions) && updater::updater_path().is_some_and(|path| path.is_file())
}

pub fn request_switch_to_classic() -> anyhow::Result<()> {
    let updater_binary = updater::updater_path()
        .filter(|path| path.is_file())
        .ok_or_else(|| anyhow::anyhow!("Updater binary not found"))?;
    let handoff_path = updater::write_data_file(HANDOFF_FILE, &handoff_document()?)?;
    let pending_path = match updater::write_pending_runtime(&PendingRuntimeSwitch {
        runtime: "electron",
        action: "switch",
        pid: std::process::id(),
    }) {
        Ok(path) => path,
        Err(error) => {
            let _ = std::fs::remove_file(&handoff_path);
            return Err(error);
        }
    };
    if let Err(error) = updater::spawn_detached(&updater_binary, &[]) {
        let _ = std::fs::remove_file(&pending_path);
        let _ = std::fs::remove_file(&handoff_path);
        anyhow::bail!(
            "Could not start the updater {}: {error}",
            updater_binary.display()
        );
    }
    Ok(())
}

pub fn switch_to_classic(cx: &mut App) {
    windows::quit_for_restart(
        |cx| match request_switch_to_classic() {
            Ok(()) => true,
            Err(error) => {
                eprintln!("switch to classic failed: {error:#}");
                toast::show_error(t("settings:desktop.classicRuntimeFailed"), cx);
                false
            }
        },
        cx,
    );
}

fn fits<Store: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<Store>(value.clone()).is_ok()
}

fn fits_store_file(file_name: &str, value: &Value) -> bool {
    match file_name {
        app_store::STORE_FILE => fits::<app_store::AppStore>(value),
        account_settings_store::STORE_FILE => {
            fits::<account_settings_store::LocalAccountSettings>(value)
        }
        space_store::STORE_FILE => fits::<space_store::SpaceStore>(value),
        channel_store::STORE_FILE => fits::<channel_store::ChannelStore>(value),
        navigation_store::STORE_FILE => fits::<NavigationHistory>(value),
        custom_status_store::STORE_FILE => fits::<CustomStatusState>(value),
        voice_store::STORE_FILE => fits::<voice_store::PersistedVoiceStore>(value),
        profile_music_store::STORE_FILE => fits::<profile_music_store::ProfileMusicStore>(value),
        _ => false,
    }
}

fn round_numbers(value: &Value) -> Value {
    match value {
        Value::Number(number) if !number.is_i64() && !number.is_u64() => number
            .as_f64()
            .map(|float| json!(float.round() as i64))
            .unwrap_or(Value::Null),
        Value::Array(items) => Value::Array(items.iter().map(round_numbers).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, inner)| (key.clone(), round_numbers(inner)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn typed_or_rounded(value: &Value, mut is_valid: impl FnMut(&Value) -> bool) -> Option<Value> {
    if is_valid(value) {
        return Some(value.clone());
    }
    let rounded = round_numbers(value);
    is_valid(&rounded).then_some(rounded)
}

struct StoreFileImport {
    object: Map<String, Value>,
    changed: bool,
}

fn open_store_file(file_name: &str) -> StoreFileImport {
    let object = load_object(file_name);
    let object = if fits_store_file(file_name, &Value::Object(object.clone())) {
        object
    } else {
        Map::new()
    };
    StoreFileImport {
        object,
        changed: false,
    }
}

fn merge_field(file_name: &str, file: &mut StoreFileImport, field: &str, value: &Value) {
    let mut candidate = file.object.clone();
    let accepted = typed_or_rounded(value, |value| {
        candidate.insert(field.to_owned(), value.clone());
        fits_store_file(file_name, &Value::Object(candidate.clone()))
    });
    match accepted {
        Some(value) => {
            file.object.insert(field.to_owned(), value);
            file.changed = true;
        }
        None => eprintln!("runtime handoff: skipped {field} for {file_name}"),
    }
}

fn import_store_fields(values: &Map<String, Value>) {
    let mut files: HashMap<&str, StoreFileImport> = HashMap::new();
    for group in &STORE_FIELDS {
        let Some(incoming) = values.get(group.store).and_then(Value::as_object) else {
            continue;
        };
        for (field, rust_field, kind) in group.fields {
            let Some(value) = incoming.get(*field).filter(|value| kind.matches(value)) else {
                continue;
            };
            if group.store == VOICE_STORE && !is_shared_device_id(value) {
                continue;
            }
            let file = files
                .entry(group.file)
                .or_insert_with(|| open_store_file(group.file));
            merge_field(group.file, file, rust_field, value);
        }
    }

    match values.get(LOCALE_KEY).and_then(Value::as_str) {
        Some(SYSTEM_LOCALE) => {
            let file = files
                .entry(app_store::STORE_FILE)
                .or_insert_with(|| open_store_file(app_store::STORE_FILE));
            merge_field(app_store::STORE_FILE, file, "locale", &Value::Null);
        }
        Some(locale) => {
            let file = files
                .entry(app_store::STORE_FILE)
                .or_insert_with(|| open_store_file(app_store::STORE_FILE));
            merge_field(app_store::STORE_FILE, file, "locale", &Value::from(locale));
        }
        None => {}
    }

    if let Some(volume) = values
        .get(PROFILE_MUSIC_VOLUME_KEY)
        .and_then(Value::as_f64)
        .filter(|volume| volume.is_finite())
    {
        let file = files
            .entry(profile_music_store::STORE_FILE)
            .or_insert_with(|| open_store_file(profile_music_store::STORE_FILE));
        merge_field(
            profile_music_store::STORE_FILE,
            file,
            "volume",
            &json!(volume.round().clamp(0.0, 100.0) as u8),
        );
    }

    for (file_name, file) in files {
        if file.changed {
            persisted::save(file_name, &Value::Object(file.object));
        }
    }
}

fn text_draft_for_rust(draft: &Value) -> Option<Value> {
    let mut draft = text_only_message_draft(draft)?;
    draft["attachments"] = json!([]);
    fits::<draft_store::MessageDraft>(&draft).then_some(draft)
}

fn import_drafts(incoming: Option<&Value>) {
    let Some(incoming) = incoming.and_then(Value::as_object) else {
        return;
    };
    let stored = load_file(draft_store::STORE_FILE);
    let mut drafts = if fits::<draft_store::DraftStore>(&stored) {
        stored.as_object().cloned().unwrap_or_default()
    } else {
        Map::new()
    };

    let mut messages = drafts
        .get("messages")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (key, draft) in incoming
        .get("messages")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if let Some(draft) = text_draft_for_rust(draft) {
            messages.insert(key.clone(), draft);
        }
    }

    let mut themes = drafts
        .get("themes")
        .and_then(|themes| themes.get("themes"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (id, theme) in incoming
        .get("themes")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if let Some(theme) = typed_or_rounded(theme, fits::<ApiTheme>) {
            themes.insert(id.clone(), theme);
        }
    }

    let mut avatars = drafts
        .get("avatars")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for avatar in incoming
        .get("avatars")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|avatars| avatars.values())
    {
        let Some(avatar) = typed_or_rounded(avatar, fits::<draft_store::AvatarDraft>) else {
            continue;
        };
        let id = avatar.get("id").cloned();
        avatars.retain(|existing| existing.get("id") != id.as_ref());
        avatars.push(avatar);
    }

    drafts.insert("messages".to_owned(), Value::Object(messages));
    drafts.insert("themes".to_owned(), json!({ "themes": themes }));
    drafts.insert("avatars".to_owned(), Value::Array(avatars));
    let drafts = Value::Object(drafts);
    if fits::<draft_store::DraftStore>(&drafts) {
        persisted::save(draft_store::STORE_FILE, &drafts);
    } else {
        eprintln!("runtime handoff: skipped drafts");
    }
}

fn rust_recent_emoji(recent: &Value) -> Option<Value> {
    let emoji = if recent.get("type").and_then(Value::as_str) == Some("custom") {
        json!({
            "unified": "",
            "skinTone": null,
            "custom": {
                "id": recent.get("id")?.as_str()?,
                "name": recent.get("name")?.as_str()?,
                "url": recent.get("url")?.as_str()?,
                "animated": recent.get("animated").and_then(Value::as_bool).unwrap_or(false),
            },
        })
    } else {
        json!({
            "unified": recent.get("unified")?.as_str()?,
            "skinTone": recent.get("skinTone").and_then(Value::as_str),
        })
    };
    fits::<recent_emoji_store::RecentEmoji>(&emoji).then_some(emoji)
}

fn import_raw_values(values: &Map<String, Value>) {
    if let Some(preferences) = values.get(GAME_PREFERENCES_KEY).and_then(Value::as_object) {
        let preferences: Map<String, Value> = preferences
            .iter()
            .filter_map(|(id, preference)| {
                Some((
                    id.clone(),
                    typed_or_rounded(preference, fits::<GamePreference>)?,
                ))
            })
            .collect();
        persisted::save(game_store::PREFERENCES_FILE, &Value::Object(preferences));
    }

    if let Some(custom_games) = values
        .get(CUSTOM_GAME_CATALOG_KEY)
        .and_then(Value::as_array)
    {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let custom_games: Vec<Value> = custom_games
            .iter()
            .filter_map(|game| {
                let mut game = game.as_object()?.clone();
                if !game.get("createdAt").is_some_and(Value::is_number) {
                    game.insert("createdAt".to_owned(), json!(now_ms));
                }
                typed_or_rounded(&Value::Object(game), fits::<CustomGame>)
            })
            .collect();
        persisted::save(game_store::CUSTOM_GAMES_FILE, &Value::Array(custom_games));
    }

    if let Some(recents) = values.get(RECENT_EMOJI_KEY).and_then(Value::as_array) {
        let recents: Vec<Value> = recents.iter().filter_map(rust_recent_emoji).collect();
        persisted::save(
            recent_emoji_store::STORE_FILE,
            &json!({ "recents": recents }),
        );
    }

    if let Some(colors) = values.get(RECENT_COLORS_KEY).and_then(recent_color_list) {
        persisted::save(recent_color_store::STORE_FILE, &json!({ "colors": colors }));
    }

    if let Some(filters) = values
        .get(MENTION_FILTERS_KEY)
        .filter(|filters| fits::<MentionFilters>(filters))
    {
        persisted::save(inbox_store::MENTION_FILTERS_FILE, filters);
    }
}

fn read_handoff() -> Option<Value> {
    let handoff_path = updater::updater_data_dir()?.join(HANDOFF_FILE);
    let contents = std::fs::read(&handoff_path).ok()?;
    let mut imported_name = handoff_path.as_os_str().to_owned();
    imported_name.push(".imported");
    if let Err(error) = std::fs::rename(&handoff_path, &imported_name) {
        eprintln!("could not take the runtime handoff: {error}");
        let _ = std::fs::remove_file(&handoff_path);
        return None;
    }
    if contents.len() > MAX_HANDOFF_BYTES {
        return None;
    }
    let handoff: Value = serde_json::from_slice(&contents).ok()?;
    let is_for_rust = handoff["schemaVersion"] == HANDOFF_SCHEMA_VERSION
        && handoff["from"]["runtime"] == "electron"
        && handoff["to"] == "rust";
    is_for_rust.then_some(handoff)
}

pub fn take_handoff() {
    let Some(handoff) = read_handoff() else {
        return;
    };
    apply_handoff(&handoff);
}

fn apply_handoff(handoff: &Value) {
    if let Some(values) = handoff["values"].as_object() {
        import_store_fields(values);
        import_drafts(values.get(DRAFT_STORE));
        import_raw_values(values);
    }
    if let Some(level) = handoff["main"]["zoomLevel"]
        .as_f64()
        .filter(|level| level.is_finite())
    {
        persisted::save(zoom_store::STORE_FILE, &json!({ "level": level }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_switch_matches_the_bootstrapper_format() {
        let pending = PendingRuntimeSwitch {
            runtime: "electron",
            action: "switch",
            pid: 7,
        };
        assert_eq!(
            serde_json::to_value(&pending).unwrap(),
            json!({ "runtime": "electron", "action": "switch", "pid": 7 })
        );
    }

    #[test]
    fn recent_emojis_use_electron_shape() {
        assert_eq!(
            electron_recent_emoji(&json!({ "unified": "1f600", "skinTone": null })),
            Some(json!({ "type": "standard", "unified": "1f600", "skinTone": null }))
        );
        assert_eq!(
            electron_recent_emoji(&json!({
                "unified": "",
                "skinTone": null,
                "custom": { "id": "9", "name": "wave", "url": "https://cdn/9.png", "animated": true }
            })),
            Some(json!({
                "type": "custom",
                "id": "9",
                "name": "wave",
                "url": "https://cdn/9.png",
                "animated": true
            }))
        );
    }

    #[test]
    fn message_drafts_keep_text_and_stickers_only() {
        assert_eq!(
            text_only_message_draft(&json!({
                "content": "hi",
                "stickerIds": ["1", 2],
                "attachments": [{ "path": "/tmp/a.png", "name": "a.png", "spoiler": false }]
            })),
            Some(json!({ "content": "hi", "stickerIds": ["1"] }))
        );
        assert_eq!(
            text_only_message_draft(&json!({
                "content": "",
                "stickerIds": [],
                "attachments": [{ "path": "/tmp/a.png", "name": "a.png", "spoiler": false }]
            })),
            None
        );
    }

    #[test]
    fn field_kinds_reject_wrong_types() {
        assert!(FieldKind::NullableString.matches(&Value::Null));
        assert!(!FieldKind::Number.matches(&json!("12")));
        assert!(!FieldKind::Object.matches(&json!([])));
    }

    fn empty_import() -> StoreFileImport {
        StoreFileImport {
            object: Map::new(),
            changed: false,
        }
    }

    #[test]
    fn a_bad_value_only_skips_its_own_field() {
        let mut file = empty_import();
        merge_field(
            app_store::STORE_FILE,
            &mut file,
            "badgeColor",
            &json!("#40c057"),
        );
        merge_field(
            app_store::STORE_FILE,
            &mut file,
            "callPlayerCorner",
            &json!("middle"),
        );
        merge_field(
            app_store::STORE_FILE,
            &mut file,
            "channelListWidth",
            &json!(400),
        );
        merge_field(app_store::STORE_FILE, &mut file, "locale", &Value::Null);
        assert_eq!(file.object.get("badgeColor"), Some(&json!("#40c057")));
        assert_eq!(file.object.get("channelListWidth"), Some(&json!(400)));
        assert_eq!(file.object.get("locale"), Some(&Value::Null));
        assert!(!file.object.contains_key("callPlayerCorner"));
        assert!(fits_store_file(
            app_store::STORE_FILE,
            &Value::Object(file.object)
        ));
    }

    #[test]
    fn fractional_numbers_are_rounded_for_integer_fields() {
        let mut file = empty_import();
        merge_field(
            account_settings_store::STORE_FILE,
            &mut file,
            "microphoneVolume",
            &json!(87.6),
        );
        merge_field(
            account_settings_store::STORE_FILE,
            &mut file,
            "voiceInputSensitivity",
            &json!(41.5),
        );
        assert_eq!(file.object.get("microphoneVolume"), Some(&json!(88)));
        assert_eq!(file.object.get("voiceInputSensitivity"), Some(&json!(41.5)));
    }

    #[test]
    fn recent_colors_keep_valid_hexes_in_order() {
        assert_eq!(
            recent_color_list(&json!(["#a31ee6", 7, "nope", "#A31EE6", "#00ff00"])),
            Some(vec!["#A31EE6".to_owned(), "#00FF00".to_owned()])
        );
        assert_eq!(recent_color_list(&json!({ "colors": [] })), None);
    }

    #[test]
    fn recent_emojis_survive_a_round_trip() {
        let custom = json!({
            "unified": "",
            "skinTone": null,
            "custom": { "id": "9", "name": "wave", "url": "https://cdn/9.png", "animated": false }
        });
        let standard = json!({ "unified": "1f44b", "skinTone": "1f3fd" });
        for recent in [custom, standard] {
            let electron = electron_recent_emoji(&recent).unwrap();
            assert_eq!(rust_recent_emoji(&electron), Some(recent));
        }
    }

    #[test]
    fn imported_message_drafts_have_no_attachments() {
        assert_eq!(
            text_draft_for_rust(&json!({ "content": "hey", "stickerIds": [] })),
            Some(json!({ "content": "hey", "stickerIds": [], "attachments": [] }))
        );
    }
}
