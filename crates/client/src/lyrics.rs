use serde::Deserialize;

use crate::presence::PresenceActivity;

const MIN_LYRICS_DURATION_MS: i64 = 1000;
const MAX_LYRICS_DURATION_MS: i64 = 3_600_000;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub at_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub lines: Option<Vec<LyricLine>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsTrack {
    pub track_name: String,
    pub artist_name: String,
    pub started_at: i64,
    pub duration_ms: i64,
}

impl LyricsTrack {
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.track_name,
            self.artist_name,
            (self.duration_ms as f64 / 1000.0).round() as i64
        )
    }
}

pub fn find_lyrics_activity(activities: &[PresenceActivity]) -> Option<&PresenceActivity> {
    activities.iter().find(|activity| {
        activity.activity_type == "listening" && activity.sync_lyrics == Some(true)
    })
}

pub fn lyrics_track(activity: &PresenceActivity) -> Option<LyricsTrack> {
    if activity.activity_type != "listening" || activity.sync_lyrics != Some(true) {
        return None;
    }
    let track_name = activity
        .details
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())?;
    let artist_name = activity
        .state
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())?;
    let timestamps = activity.timestamps.as_ref()?;
    let started_at = timestamps.start?;
    let ends_at = timestamps.end?;
    let duration_ms = ends_at - started_at;
    if !(MIN_LYRICS_DURATION_MS..=MAX_LYRICS_DURATION_MS).contains(&duration_ms) {
        return None;
    }
    Some(LyricsTrack {
        track_name: track_name.to_owned(),
        artist_name: artist_name.to_owned(),
        started_at,
        duration_ms,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentLyric {
    pub text: Option<String>,
    pub next_in_ms: Option<i64>,
}

pub fn current_lyric(lines: &[LyricLine], elapsed_ms: i64) -> CurrentLyric {
    let current_index = lines
        .iter()
        .take_while(|line| line.at_ms <= elapsed_ms)
        .count();
    let text = current_index
        .checked_sub(1)
        .and_then(|index| lines.get(index))
        .map(|line| line.text.clone())
        .filter(|text| !text.is_empty());
    let next_in_ms = lines.get(current_index).map(|next| next.at_ms - elapsed_ms);
    CurrentLyric { text, next_in_ms }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presence::ActivityTimestamps;

    fn line(at_ms: i64, text: &str) -> LyricLine {
        LyricLine {
            at_ms,
            text: text.to_owned(),
        }
    }

    #[test]
    fn current_line_and_next_change() {
        let lines = vec![line(1000, "one"), line(3000, ""), line(5000, "three")];
        assert_eq!(
            current_lyric(&lines, 500),
            CurrentLyric {
                text: None,
                next_in_ms: Some(500)
            }
        );
        assert_eq!(current_lyric(&lines, 1500).text.as_deref(), Some("one"));
        assert_eq!(current_lyric(&lines, 3500).text, None);
        assert_eq!(
            current_lyric(&lines, 6000),
            CurrentLyric {
                text: Some("three".to_owned()),
                next_in_ms: None
            }
        );
    }

    #[test]
    fn tracks_need_sync_lyrics_title_artist_and_sane_duration() {
        let activity = PresenceActivity {
            activity_type: "listening".to_owned(),
            details: Some("Song".to_owned()),
            state: Some("Artist".to_owned()),
            sync_lyrics: Some(true),
            timestamps: Some(ActivityTimestamps {
                start: Some(10_000),
                end: Some(190_400),
            }),
            ..PresenceActivity::default()
        };
        let track = lyrics_track(&activity).unwrap();
        assert_eq!(track.key(), "Song|Artist|180");
        let without_sync = PresenceActivity {
            sync_lyrics: None,
            ..activity.clone()
        };
        assert!(lyrics_track(&without_sync).is_none());
        let too_long = PresenceActivity {
            timestamps: Some(ActivityTimestamps {
                start: Some(0),
                end: Some(MAX_LYRICS_DURATION_MS + 1),
            }),
            ..activity
        };
        assert!(lyrics_track(&too_long).is_none());
    }
}
