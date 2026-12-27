use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const MAX_ACTIVITIES: usize = 5;
pub const SEEK_TOLERANCE_MS: i64 = 2000;

#[cfg(not(any(windows, target_os = "macos")))]
pub const MEDIA_APPS: &[(&str, &str)] = &[
    ("Spotify", "spotify"),
    ("Apple Music", "apple-music"),
    ("TIDAL", "tidal"),
    ("Deezer", "deezer"),
    ("Amazon Music", "amazon-music"),
    ("YouTube Music", "youtube-music"),
    ("Rhythmbox", "rhythmbox"),
    ("Strawberry", "strawberry"),
    ("Clementine", "clementine"),
    ("Elisa", "elisa"),
    ("Audacious", "audacious"),
    ("Lollypop", "lollypop"),
    ("Amberol", "amberol"),
    ("Quod Libet", "quod-libet"),
    ("Tauon", "tauon"),
    ("Feishin", "feishin"),
];

#[cfg(target_os = "macos")]
pub const MEDIA_APPS: &[(&str, &str)] = &[
    ("Spotify", "spotify"),
    ("Apple Music", "apple-music"),
    ("TIDAL", "tidal"),
    ("Deezer", "deezer"),
    ("Amazon Music", "amazon-music"),
    ("YouTube Music", "youtube-music"),
    ("foobar2000", "foobar2000"),
];

#[cfg(windows)]
pub const MEDIA_APPS: &[(&str, &str)] = &[
    ("Spotify", "spotify"),
    ("Apple Music", "apple-music"),
    ("TIDAL", "tidal"),
    ("Deezer", "deezer"),
    ("Amazon Music", "amazon-music"),
    ("YouTube Music", "youtube-music"),
    ("foobar2000", "foobar2000"),
    ("MusicBee", "musicbee"),
    ("AIMP", "aimp"),
];

#[cfg(not(any(windows, target_os = "macos")))]
const MEDIA_APP_ALIASES: &[(&str, &str)] = &[
    ("ncspot", "spotify"),
    ("High Tide", "tidal"),
    ("Cider", "apple-music"),
];

#[cfg(any(windows, target_os = "macos"))]
const MEDIA_APP_ALIASES: &[(&str, &str)] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSnapshot {
    pub track_key: String,
    pub source_app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub is_playing: bool,
    pub started_at: Option<i64>,
}

pub fn track_key(source_app_id: &str, title: &str, artist: &str, album: &str) -> String {
    [source_app_id, title, artist, album].join("|")
}

pub fn has_meaningful_change(
    previous: Option<&MediaSnapshot>,
    next: Option<&MediaSnapshot>,
) -> bool {
    let (Some(previous), Some(next)) = (previous, next) else {
        return previous.is_some() != next.is_some();
    };
    if previous.source_app_id != next.source_app_id
        || previous.title != next.title
        || previous.artist != next.artist
        || previous.duration_ms != next.duration_ms
        || previous.is_playing != next.is_playing
    {
        return true;
    }
    match (previous.started_at, next.started_at) {
        (Some(previous_start), Some(next_start)) => {
            (previous_start - next_start).abs() > SEEK_TOLERANCE_MS
        }
        _ => false,
    }
}

fn normalize_media_name(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

pub fn find_media_app(source_app_id: &str) -> Option<(&'static str, &'static str)> {
    let normalized_source = normalize_media_name(source_app_id);
    let (_name, matched_id) = MEDIA_APPS
        .iter()
        .chain(MEDIA_APP_ALIASES)
        .find(|(name, _application_id)| normalized_source.contains(&normalize_media_name(name)))?;
    MEDIA_APPS
        .iter()
        .find(|(_name, application_id)| application_id == matched_id)
        .copied()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityTimestamps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceActivity {
    #[serde(rename = "type")]
    pub activity_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamps: Option<ActivityTimestamps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_lyrics: Option<bool>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEmoji {
    pub id: Option<String>,
    pub name: String,
    pub animated: Option<bool>,
}

impl PresenceActivity {
    pub fn emoji(&self) -> Option<ActivityEmoji> {
        let emoji = self.extra.get("emoji")?.as_object()?;
        let id = emoji
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        let name = emoji
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        let animated = emoji.get("animated").and_then(serde_json::Value::as_bool);
        (id.is_some() || !name.is_empty()).then_some(ActivityEmoji { id, name, animated })
    }

    pub fn custom_status_text(&self) -> String {
        self.state
            .as_deref()
            .or(self.name.as_deref())
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

pub fn parse_activities(values: &[serde_json::Value]) -> Vec<PresenceActivity> {
    values
        .iter()
        .filter_map(|value| serde_json::from_value(value.clone()).ok())
        .collect()
}

pub fn custom_activity(activities: &[PresenceActivity]) -> Option<&PresenceActivity> {
    activities
        .iter()
        .find(|activity| activity.activity_type == "custom")
}

pub fn non_custom_activities(activities: &[PresenceActivity]) -> Vec<&PresenceActivity> {
    activities
        .iter()
        .filter(|activity| activity.activity_type != "custom")
        .collect()
}

pub fn activity_type_label(activity_type: &str) -> Option<String> {
    match activity_type {
        "playing" => Some(mutualzz_i18n::t("common:activity.playing")),
        "listening" => Some(mutualzz_i18n::t("common:activity.listening")),
        _ => None,
    }
}

pub fn format_activity_primary(activity: &PresenceActivity) -> String {
    activity.name.clone().unwrap_or_default()
}

pub fn format_activity_secondary(activity: &PresenceActivity) -> Option<String> {
    let details = activity
        .details
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let state = activity
        .state
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match (details, state) {
        (Some(details), Some(state)) if details != state => Some(format!("{details} · {state}")),
        (Some(details), _) => Some(details.to_owned()),
        (None, state) => state.map(str::to_owned),
    }
}

pub fn small_activity_line(activity: &PresenceActivity) -> String {
    let title = format_activity_primary(activity);
    let secondary = format_activity_secondary(activity);
    match (activity_type_label(&activity.activity_type), secondary) {
        (Some(label), Some(secondary)) => format!("{label} {title} · {secondary}"),
        (Some(label), None) => format!("{label} {title}"),
        (None, Some(secondary)) => format!("{title} · {secondary}"),
        (None, None) => title,
    }
}

pub fn format_track_clock(total_ms: i64) -> String {
    let total_seconds = (total_ms.max(0)) / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn format_activity_elapsed_clock(start: Option<i64>, now: i64) -> Option<String> {
    let start = start?;
    (start <= now).then(|| format_track_clock(now - start))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActivityProgress {
    pub elapsed_ms: i64,
    pub duration_ms: i64,
    pub fraction: f32,
}

pub fn activity_progress(activity: &PresenceActivity, now: i64) -> Option<ActivityProgress> {
    let timestamps = activity.timestamps.as_ref()?;
    let (start, end) = (timestamps.start?, timestamps.end?);
    if end <= start {
        return None;
    }
    let duration_ms = end - start;
    let elapsed_ms = (now - start).clamp(0, duration_ms);
    Some(ActivityProgress {
        elapsed_ms,
        duration_ms,
        fraction: elapsed_ms as f32 / duration_ms as f32,
    })
}

pub fn activity_link_host(url: Option<&str>) -> Option<String> {
    let parsed = url::Url::parse(url?).ok()?;
    let host = parsed.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

pub fn media_activity(
    media: &MediaSnapshot,
    disabled_music_apps: &[String],
    sync_lyrics: bool,
    artwork_url: Option<&str>,
) -> Option<PresenceActivity> {
    if !media.is_playing {
        return None;
    }
    let started_at = media.started_at?;
    let (name, application_id) = find_media_app(&media.source_app_id)?;
    if disabled_music_apps.iter().any(|id| id == application_id) {
        return None;
    }
    let mut assets = serde_json::Map::new();
    if let Some(url) = artwork_url {
        assets.insert("largeImageUrl".to_owned(), url.into());
    }
    Some(PresenceActivity {
        activity_type: "listening".to_owned(),
        name: Some(name.to_owned()),
        application_id: Some(application_id.to_owned()),
        details: Some(media.title.clone()),
        state: Some(media.artist.clone()),
        assets: Some(assets),
        sync_lyrics: sync_lyrics.then_some(true),
        timestamps: Some(ActivityTimestamps {
            start: Some(started_at),
            end: (media.duration_ms > 0).then_some(started_at + media.duration_ms),
        }),
        ..PresenceActivity::default()
    })
}

fn activity_key(activity: &PresenceActivity) -> String {
    match &activity.application_id {
        Some(application_id) => format!("id:{}", application_id.to_lowercase()),
        None => format!(
            "name:{}",
            activity.name.as_deref().unwrap_or_default().to_lowercase()
        ),
    }
}

fn type_order(activity_type: &str) -> u8 {
    match activity_type {
        "playing" => 0,
        "listening" => 1,
        _ => 99,
    }
}

pub struct MergeInput<'input> {
    pub process_activities: &'input [PresenceActivity],
    pub rpc_activities: &'input [PresenceActivity],
    pub media_activity: Option<&'input PresenceActivity>,
    pub custom_activity: Option<&'input PresenceActivity>,
    pub previous_activities: &'input [PresenceActivity],
    pub now_ms: i64,
}

pub fn merge_activities(input: MergeInput) -> Vec<PresenceActivity> {
    let previous_by_key: HashMap<String, &PresenceActivity> = input
        .previous_activities
        .iter()
        .filter(|activity| activity.activity_type != "custom")
        .map(|activity| (activity_key(activity), activity))
        .collect();
    let mut games: Vec<(String, PresenceActivity)> = Vec::new();
    let mut upsert = |activity: &PresenceActivity| {
        let key = activity_key(activity);
        let existing_index = games.iter().position(|(game_key, _)| *game_key == key);
        let previous = previous_by_key
            .get(&key)
            .copied()
            .cloned()
            .or_else(|| existing_index.map(|index| games[index].1.clone()));
        let merged = PresenceActivity {
            application_id: activity.application_id.clone().or_else(|| {
                previous
                    .as_ref()
                    .and_then(|prev| prev.application_id.clone())
            }),
            url: activity
                .url
                .clone()
                .or_else(|| previous.as_ref().and_then(|prev| prev.url.clone())),
            assets: activity
                .assets
                .clone()
                .or_else(|| previous.as_ref().and_then(|prev| prev.assets.clone())),
            timestamps: activity
                .timestamps
                .clone()
                .or_else(|| previous.as_ref().and_then(|prev| prev.timestamps.clone()))
                .or(Some(ActivityTimestamps {
                    start: Some(input.now_ms),
                    end: None,
                })),
            ..activity.clone()
        };
        match existing_index {
            Some(index) => games[index].1 = merged,
            None => games.push((key, merged)),
        }
    };
    for activity in input.process_activities {
        upsert(activity);
    }
    for activity in input.rpc_activities {
        upsert(activity);
    }
    if let Some(activity) = input.media_activity {
        upsert(activity);
    }
    let mut sorted: Vec<PresenceActivity> = games.into_iter().map(|(_, game)| game).collect();
    sorted.sort_by(|first, second| {
        type_order(&first.activity_type)
            .cmp(&type_order(&second.activity_type))
            .then_with(|| {
                let start = |activity: &PresenceActivity| {
                    activity
                        .timestamps
                        .as_ref()
                        .and_then(|timestamps| timestamps.start)
                        .unwrap_or(0)
                };
                start(second).cmp(&start(first))
            })
    });
    input
        .custom_activity
        .cloned()
        .into_iter()
        .chain(sorted)
        .take(MAX_ACTIVITIES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> MediaSnapshot {
        MediaSnapshot {
            track_key: track_key("Spotify.exe", "Song", "Artist", "Album"),
            source_app_id: "Spotify.exe".to_owned(),
            title: "Song".to_owned(),
            artist: "Artist".to_owned(),
            album: "Album".to_owned(),
            position_ms: 1000,
            duration_ms: 180_000,
            is_playing: true,
            started_at: Some(10_000),
        }
    }

    #[test]
    fn clocks_and_progress_match_activity_display() {
        assert_eq!(format_track_clock(65_000), "1:05");
        assert_eq!(format_track_clock(3_725_000), "1:02:05");
        assert_eq!(format_activity_elapsed_clock(Some(10), 5), None);
        let activity = media_activity(&snapshot(), &[], false, None).unwrap();
        let progress = activity_progress(&activity, 100_000).unwrap();
        assert_eq!(progress.elapsed_ms, 90_000);
        assert_eq!(progress.duration_ms, 180_000);
        assert_eq!(
            activity_link_host(Some("https://www.example.com/x")),
            Some("example.com".to_owned())
        );
    }

    #[test]
    fn small_activity_line_matches_electron() {
        let activity = PresenceActivity {
            activity_type: "listening".to_owned(),
            name: Some("Spotify".to_owned()),
            details: Some("Song".to_owned()),
            state: Some("Artist".to_owned()),
            ..PresenceActivity::default()
        };
        assert_eq!(
            small_activity_line(&activity),
            "Listening Spotify · Song · Artist"
        );
        let same = PresenceActivity {
            state: Some("Song".to_owned()),
            ..activity.clone()
        };
        assert_eq!(small_activity_line(&same), "Listening Spotify · Song");
        let other = PresenceActivity {
            activity_type: "watching".to_owned(),
            details: None,
            state: None,
            ..activity
        };
        assert_eq!(small_activity_line(&other), "Spotify");
    }

    #[test]
    fn custom_status_emoji_and_text_parse_from_extra_fields() {
        let activities = parse_activities(&[serde_json::json!({
            "type": "custom",
            "name": "Custom Status",
            "state": " brb ",
            "emoji": { "name": "🔥" }
        })]);
        let custom = custom_activity(&activities).unwrap();
        assert_eq!(custom.custom_status_text(), "brb");
        assert_eq!(
            custom.emoji(),
            Some(ActivityEmoji {
                id: None,
                name: "🔥".to_owned(),
                animated: None,
            })
        );
        assert!(non_custom_activities(&activities).is_empty());
    }

    #[test]
    fn media_apps_match_by_name_like_electron() {
        assert_eq!(
            find_media_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            Some(("Spotify", "spotify"))
        );
        assert_eq!(
            find_media_app("com.github.th-ch.youtube-music"),
            Some(("YouTube Music", "youtube-music"))
        );
        assert_eq!(find_media_app("chrome.exe"), None);
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_players_match_by_identity() {
        assert_eq!(
            find_media_app("Quod Libet"),
            Some(("Quod Libet", "quod-libet"))
        );
        assert_eq!(find_media_app("Tidal Hi-Fi"), Some(("TIDAL", "tidal")));
        assert_eq!(find_media_app("Elisa"), Some(("Elisa", "elisa")));
        assert_eq!(find_media_app("foobar2000"), None);
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_clients_show_as_the_service_they_play() {
        assert_eq!(find_media_app("ncspot"), Some(("Spotify", "spotify")));
        assert_eq!(find_media_app("High Tide"), Some(("TIDAL", "tidal")));
        assert_eq!(
            find_media_app("Cider"),
            Some(("Apple Music", "apple-music"))
        );
    }

    #[test]
    fn listening_activity_has_timestamps_and_respects_disabled_apps() {
        let activity = media_activity(&snapshot(), &[], false, Some("https://art")).unwrap();
        assert_eq!(activity.activity_type, "listening");
        assert_eq!(
            activity.timestamps,
            Some(ActivityTimestamps {
                start: Some(10_000),
                end: Some(190_000)
            })
        );
        let json = serde_json::to_value(&activity).unwrap();
        assert_eq!(json["assets"]["largeImageUrl"], "https://art");
        assert!(json.get("syncLyrics").is_none());
        assert!(media_activity(&snapshot(), &["spotify".to_owned()], false, None).is_none());
        let paused = MediaSnapshot {
            is_playing: false,
            ..snapshot()
        };
        assert!(media_activity(&paused, &[], false, None).is_none());
    }

    #[test]
    fn small_seeks_are_not_meaningful_changes() {
        let moved = MediaSnapshot {
            started_at: Some(11_500),
            ..snapshot()
        };
        assert!(!has_meaningful_change(Some(&snapshot()), Some(&moved)));
        let seeked = MediaSnapshot {
            started_at: Some(20_000),
            ..snapshot()
        };
        assert!(has_meaningful_change(Some(&snapshot()), Some(&seeked)));
        assert!(has_meaningful_change(None, Some(&snapshot())));
    }

    #[test]
    fn merge_puts_custom_first_then_playing_then_listening() {
        let listening = media_activity(&snapshot(), &[], false, None).unwrap();
        let game = PresenceActivity {
            activity_type: "playing".to_owned(),
            name: Some("Game".to_owned()),
            ..PresenceActivity::default()
        };
        let custom = PresenceActivity {
            activity_type: "custom".to_owned(),
            ..PresenceActivity::default()
        };
        let merged = merge_activities(MergeInput {
            process_activities: std::slice::from_ref(&game),
            rpc_activities: &[],
            media_activity: Some(&listening),
            custom_activity: Some(&custom),
            previous_activities: &[],
            now_ms: 5,
        });
        let types: Vec<&str> = merged
            .iter()
            .map(|activity| activity.activity_type.as_str())
            .collect();
        assert_eq!(types, ["custom", "playing", "listening"]);
        assert_eq!(merged[1].timestamps.as_ref().unwrap().start, Some(5));
    }
}
