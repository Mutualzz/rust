use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PROFILE_MUSIC_VOLUME: u8 = 45;
pub const PREVIEW_FALLBACK_SECONDS: f64 = 30.0;
const MAX_AUDIO_BYTES: usize = 20 * 1024 * 1024;
const MUSIC_FALLBACK_TITLE: &str = "Music";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicTrack {
    pub source: String,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub artists: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub preview_url: Option<String>,
    #[serde(default)]
    pub track_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicArtist {
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub genre: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicSearchResults {
    #[serde(default)]
    pub tracks: Vec<MusicTrack>,
    #[serde(default)]
    pub artists: Vec<MusicArtist>,
}

static SPOTIFY_TRACK_URL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"(?i)^https://open\.spotify\.com/(?:intl-[a-z]{2}(?:-[a-z]{2,4})?/)?track/([A-Za-z0-9]{22})(?:[/?#].*)?$",
    )
    .expect("valid Spotify track pattern")
});

pub fn spotify_track_id(url: &str) -> Option<String> {
    SPOTIFY_TRACK_URL
        .captures(url.trim())
        .and_then(|captures| captures.get(1))
        .map(|id| id.as_str().to_owned())
}

pub fn spotify_track_embed_url(track_id: &str) -> String {
    format!("https://open.spotify.com/embed/track/{track_id}")
}

pub fn spotify_track_url(track_id: &str) -> String {
    format!("https://open.spotify.com/track/{track_id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicPlaybackMode {
    Audio,
    Youtube,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicBlockFields<'a> {
    pub title: Option<&'a str>,
    pub artists: Option<&'a str>,
    pub image: Option<&'a str>,
    pub preview_url: Option<&'a str>,
    pub track_url: Option<&'a str>,
    pub track: Option<&'a serde_json::Value>,
    pub youtube_url: Option<&'a str>,
    pub audio_hash: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicBlockDisplay {
    pub title: String,
    pub artists: Option<String>,
    pub image: Option<String>,
    pub open_url: Option<String>,
    pub source: Option<String>,
    pub track: Option<MusicTrack>,
    pub audio_hash: Option<String>,
    pub initial_audio_url: Option<String>,
    pub youtube_video_id: Option<String>,
}

impl MusicBlockDisplay {
    pub fn is_full_song(&self) -> bool {
        self.audio_hash.is_some()
    }

    pub fn playback_mode(&self, audio_url: Option<&str>) -> Option<MusicPlaybackMode> {
        if audio_url.is_some() || self.track.is_some() {
            Some(MusicPlaybackMode::Audio)
        } else if self.youtube_video_id.is_some() {
            Some(MusicPlaybackMode::Youtube)
        } else {
            None
        }
    }

    pub fn source_badge(&self, audio_url: Option<&str>) -> Option<&'static str> {
        if self.is_full_song() {
            Some("Full song")
        } else if self.youtube_video_id.is_some() && audio_url.is_none() && self.track.is_none() {
            Some("YouTube")
        } else if audio_url.is_some() || self.track.is_some() {
            Some("30s preview")
        } else {
            None
        }
    }

    pub fn from_itunes(&self) -> bool {
        !self.is_full_song() && self.source.as_deref() == Some("itunes")
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}

pub fn extract_youtube_video_id(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if host.contains("youtube.com") {
        return parsed
            .query_pairs()
            .find(|(key, _)| key == "v")
            .map(|(_, value)| value.into_owned());
    }
    if host == "youtu.be" {
        let id = parsed.path().trim_start_matches('/');
        return non_empty(id.split('?').next()).map(str::to_owned);
    }
    None
}

pub fn music_block_display(
    fields: MusicBlockFields,
    audio_url_for_hash: impl Fn(&str) -> String,
) -> MusicBlockDisplay {
    let track: Option<MusicTrack> = fields
        .track
        .and_then(|value| serde_json::from_value(value.clone()).ok());
    let audio_hash = non_empty(fields.audio_hash).map(str::to_owned);
    let owned = |value: Option<&str>| value.map(str::to_owned);
    let (title, artists, image, source) = match &audio_hash {
        Some(_) => (
            owned(fields.title).unwrap_or_else(|| MUSIC_FALLBACK_TITLE.to_owned()),
            owned(fields.artists),
            owned(fields.image),
            None,
        ),
        None => {
            let track_ref = track.as_ref();
            (
                track_ref
                    .and_then(|track| track.name.clone())
                    .or_else(|| owned(fields.title))
                    .or_else(|| owned(fields.track_url))
                    .unwrap_or_else(|| MUSIC_FALLBACK_TITLE.to_owned()),
                track_ref
                    .and_then(|track| track.artists.clone())
                    .or_else(|| owned(fields.artists)),
                track_ref
                    .and_then(|track| track.image.clone())
                    .or_else(|| owned(fields.image)),
                track_ref.map(|track| track.source.clone()),
            )
        }
    };
    let open_url = track
        .as_ref()
        .and_then(|track| track.track_url.clone())
        .or_else(|| owned(fields.track_url));
    let initial_audio_url = match &audio_hash {
        Some(hash) => Some(audio_url_for_hash(hash)),
        None => track
            .as_ref()
            .and_then(|track| track.preview_url.clone())
            .or_else(|| owned(fields.preview_url)),
    };
    let youtube_video_id = non_empty(fields.youtube_url).and_then(extract_youtube_video_id);
    MusicBlockDisplay {
        title,
        artists,
        image,
        open_url,
        source,
        track,
        audio_hash,
        initial_audio_url,
        youtube_video_id,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMusicTrackRef {
    pub source: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMusicEmbed {
    pub embed_url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMusic {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub author_name: Option<String>,
    #[serde(default)]
    pub audio_hash: Option<String>,
    #[serde(default)]
    pub preview_url: Option<String>,
    #[serde(default)]
    pub music_track: Option<ProfileMusicTrackRef>,
    #[serde(default)]
    pub youtube: Option<ProfileMusicEmbed>,
    #[serde(default)]
    pub apple: Option<ProfileMusicEmbed>,
    #[serde(default)]
    pub spotify: Option<ProfileMusicSpotify>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ProfileMusicSpotify {
    #[serde(rename = "type")]
    pub spotify_type: String,
    pub id: String,
}

const UPLOADED_TRACK_LABEL: &str = "Uploaded track";

pub fn is_profile_music_audio_hash(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_hexdigit() || character == '_')
}

pub struct DraftMusicFields<'a> {
    pub url: Option<&'a str>,
    pub track_id: Option<&'a str>,
    pub track_selection: Option<&'a MusicTrack>,
}

pub fn draft_profile_music(
    fields: DraftMusicFields,
    saved: Option<&ProfileMusic>,
) -> Option<ProfileMusic> {
    let url = fields.url.filter(|url| !url.is_empty());
    let track_id = fields.track_id.filter(|id| !id.is_empty());
    if let (Some(_), Some(track)) = (track_id, fields.track_selection) {
        return Some(ProfileMusic {
            url: track.track_url.clone().unwrap_or_default(),
            title: track.name.clone(),
            image: track.image.clone(),
            author_name: track.artists.clone(),
            preview_url: track.preview_url.clone(),
            music_track: Some(ProfileMusicTrackRef {
                source: track.source.clone(),
                id: track.id.clone(),
            }),
            ..ProfileMusic::default()
        });
    }
    if url.is_none() && track_id.is_none() {
        return None;
    }
    if let Some(hash) = url.filter(|url| is_profile_music_audio_hash(url)) {
        let title = match saved.filter(|saved| saved.audio_hash.as_deref() == Some(hash)) {
            Some(saved) => saved
                .title
                .clone()
                .unwrap_or_else(|| PROFILE_MUSIC_FALLBACK_TITLE.to_owned()),
            None => PROFILE_MUSIC_FALLBACK_TITLE.to_owned(),
        };
        return Some(ProfileMusic {
            url: hash.to_owned(),
            audio_hash: Some(hash.to_owned()),
            title: Some(title),
            ..ProfileMusic::default()
        });
    }
    if let (Some(track_id), Some(saved)) = (track_id, saved) {
        let saved_track = saved.music_track.as_ref().map(|track| track.id.as_str());
        let saved_spotify = saved.spotify.as_ref().map(|spotify| spotify.id.as_str());
        if saved_track == Some(track_id) || saved_spotify == Some(track_id) {
            return Some(saved.clone());
        }
    }
    if let (Some(url), Some(saved)) = (url, saved)
        && saved.url == url
    {
        return Some(saved.clone());
    }
    url.map(|url| ProfileMusic {
        url: url.to_owned(),
        title: Some(PROFILE_MUSIC_FALLBACK_TITLE.to_owned()),
        ..ProfileMusic::default()
    })
}
const PROFILE_MUSIC_FALLBACK_TITLE: &str = "Profile music";

impl ProfileMusic {
    pub fn parse(value: &serde_json::Value) -> Option<Self> {
        serde_json::from_value(value.clone()).ok()
    }

    pub fn label(&self) -> String {
        if let Some(title) = non_empty(self.title.as_deref()) {
            return title.to_owned();
        }
        if self.audio_hash.is_some() {
            return UPLOADED_TRACK_LABEL.to_owned();
        }
        reqwest::Url::parse(&self.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .map(|host| host.trim_start_matches("www.").to_owned())
            .unwrap_or_else(|| PROFILE_MUSIC_FALLBACK_TITLE.to_owned())
    }

    pub fn has_preview(&self) -> bool {
        self.preview_url.is_some() || self.audio_hash.is_some() || self.music_track.is_some()
    }

    pub fn hidden_embed_url(&self) -> Option<String> {
        if self.audio_hash.is_some() {
            return None;
        }
        let base = self
            .youtube
            .as_ref()
            .or(self.apple.as_ref())
            .map(|embed| embed.embed_url.as_str())?;
        let separator = if base.contains('?') { '&' } else { '?' };
        Some(format!("{base}{separator}autoplay=1"))
    }

    pub fn initial_playback_url(
        &self,
        audio_url_for_hash: impl Fn(&str) -> String,
    ) -> Option<String> {
        match self.audio_hash.as_deref() {
            Some(hash) => Some(audio_url_for_hash(hash)),
            None => self.preview_url.clone(),
        }
    }

    pub fn can_play(&self, audio_url_for_hash: impl Fn(&str) -> String) -> bool {
        self.initial_playback_url(audio_url_for_hash).is_some()
            || self.music_track.is_some()
            || self.hidden_embed_url().is_some()
    }

    pub fn open_url(&self) -> Option<&str> {
        self.url.starts_with("http").then_some(self.url.as_str())
    }
}

pub fn clamp_volume_percent(percent: f32) -> u8 {
    percent.round().clamp(0.0, 100.0) as u8
}

pub fn volume_to_gain(percent: u8) -> f32 {
    let normalized = (f32::from(percent) / 100.0).clamp(0.0, 1.0);
    normalized * normalized
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".to_owned();
    }
    let total = seconds.floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

pub async fn download_audio(url: &str) -> Result<Vec<u8>> {
    let bytes = crate::download::download_public(url, MAX_AUDIO_BYTES).await?;
    Ok(strip_id3v2_tag(bytes))
}

const ID3V2_HEADER_LENGTH: usize = 10;
const ID3V2_FOOTER_FLAG: u8 = 0x10;

pub fn strip_id3v2_tag(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.len() < ID3V2_HEADER_LENGTH || !bytes.starts_with(b"ID3") {
        return bytes;
    }
    let size_bytes = &bytes[6..ID3V2_HEADER_LENGTH];
    if size_bytes.iter().any(|byte| byte & 0x80 != 0) {
        return bytes;
    }
    let tag_size = size_bytes
        .iter()
        .fold(0usize, |size, byte| (size << 7) | usize::from(*byte));
    let footer_length = if bytes[5] & ID3V2_FOOTER_FLAG != 0 {
        ID3V2_HEADER_LENGTH
    } else {
        0
    };
    let total = ID3V2_HEADER_LENGTH + tag_size + footer_length;
    if total >= bytes.len() {
        return bytes;
    }
    bytes.drain(..total);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id3v2_tags_are_stripped_before_decoding() {
        let mut empty_tag = b"ID3      ".to_vec();
        empty_tag.extend_from_slice(&[0xff, 0xfb, 0x92, 0x64]);
        assert_eq!(strip_id3v2_tag(empty_tag), vec![0xff, 0xfb, 0x92, 0x64]);
        let mut sized_tag = b"ID3    ".to_vec();
        sized_tag.extend(std::iter::repeat_n(0u8, 129));
        sized_tag.extend_from_slice(&[0xff, 0xfb]);
        assert_eq!(strip_id3v2_tag(sized_tag), vec![0xff, 0xfb]);
        let untagged = vec![0xff, 0xfb, 0x92, 0x64];
        assert_eq!(strip_id3v2_tag(untagged.clone()), untagged);
        let truncated = b"ID3    ".to_vec();
        assert_eq!(strip_id3v2_tag(truncated.clone()), truncated);
    }

    #[test]
    fn draft_music_follows_electron_precedence() {
        let empty = DraftMusicFields {
            url: None,
            track_id: None,
            track_selection: None,
        };
        assert_eq!(draft_profile_music(empty, None), None);
        let uploaded = draft_profile_music(
            DraftMusicFields {
                url: Some("abc123"),
                track_id: None,
                track_selection: None,
            },
            None,
        )
        .unwrap();
        assert_eq!(uploaded.audio_hash.as_deref(), Some("abc123"));
        assert_eq!(uploaded.title.as_deref(), Some("Profile music"));
        let link = draft_profile_music(
            DraftMusicFields {
                url: Some("https://youtu.be/x"),
                track_id: None,
                track_selection: None,
            },
            None,
        )
        .unwrap();
        assert_eq!(link.url, "https://youtu.be/x");
        assert_eq!(link.audio_hash, None);
    }

    fn fields() -> MusicBlockFields<'static> {
        MusicBlockFields {
            title: None,
            artists: None,
            image: None,
            preview_url: None,
            track_url: None,
            track: None,
            youtube_url: None,
            audio_hash: None,
        }
    }

    #[test]
    fn youtube_ids_match_the_electron_parser() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=abc123&t=4"),
            Some("abc123".to_owned())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/xyz789"),
            Some("xyz789".to_owned())
        );
        assert_eq!(extract_youtube_video_id("not a url"), None);
        assert_eq!(extract_youtube_video_id("https://vimeo.com/1"), None);
    }

    #[test]
    fn uploaded_songs_use_the_block_fields_and_cdn_url() {
        let display = music_block_display(
            MusicBlockFields {
                title: Some("Song"),
                audio_hash: Some("abc"),
                ..fields()
            },
            |hash| format!("cdn/{hash}.mp3"),
        );
        assert_eq!(display.title, "Song");
        assert_eq!(display.initial_audio_url.as_deref(), Some("cdn/abc.mp3"));
        assert_eq!(
            display.playback_mode(display.initial_audio_url.as_deref()),
            Some(MusicPlaybackMode::Audio)
        );
        assert_eq!(display.source_badge(None), Some("Full song"));
        assert_eq!(display.source, None);
    }

    #[test]
    fn search_tracks_win_over_block_fields() {
        let track = serde_json::json!({
            "source": "itunes",
            "id": "1",
            "name": "Track",
            "artists": "Artist",
            "previewUrl": "https://preview",
            "trackUrl": "https://open"
        });
        let display = music_block_display(
            MusicBlockFields {
                title: Some("Old"),
                track: Some(&track),
                ..fields()
            },
            |hash| hash.to_owned(),
        );
        assert_eq!(display.title, "Track");
        assert_eq!(display.artists.as_deref(), Some("Artist"));
        assert_eq!(display.open_url.as_deref(), Some("https://open"));
        assert!(display.from_itunes());
        assert_eq!(display.source_badge(None), Some("30s preview"));
    }

    #[test]
    fn youtube_only_blocks_use_youtube_mode() {
        let display = music_block_display(
            MusicBlockFields {
                youtube_url: Some("https://youtu.be/vid"),
                ..fields()
            },
            |hash| hash.to_owned(),
        );
        assert_eq!(
            display.playback_mode(None),
            Some(MusicPlaybackMode::Youtube)
        );
        assert_eq!(display.source_badge(None), Some("YouTube"));
    }

    #[test]
    fn profile_music_labels_and_embeds_match_the_electron_helpers() {
        let youtube = ProfileMusic::parse(&serde_json::json!({
            "url": "https://www.youtube.com/watch?v=abc",
            "youtube": { "videoId": "abc", "embedUrl": "https://www.youtube-nocookie.com/embed/abc" }
        }))
        .unwrap();
        assert_eq!(youtube.label(), "youtube.com");
        assert_eq!(
            youtube.hidden_embed_url().as_deref(),
            Some("https://www.youtube-nocookie.com/embed/abc?autoplay=1")
        );
        assert!(!youtube.has_preview());
        assert!(youtube.can_play(|hash| hash.to_owned()));
        let uploaded =
            ProfileMusic::parse(&serde_json::json!({ "url": "abc", "audioHash": "abc" })).unwrap();
        assert_eq!(uploaded.label(), "Uploaded track");
        assert_eq!(uploaded.hidden_embed_url(), None);
        assert_eq!(uploaded.open_url(), None);
        assert_eq!(
            uploaded
                .initial_playback_url(|hash| format!("cdn/{hash}"))
                .as_deref(),
            Some("cdn/abc")
        );
    }

    #[test]
    fn volume_and_time_helpers_match_electron() {
        assert_eq!(clamp_volume_percent(120.4), 100);
        assert_eq!(clamp_volume_percent(44.6), 45);
        assert!((volume_to_gain(50) - 0.25).abs() < f32::EPSILON);
        assert_eq!(format_time(125.9), "2:05");
        assert_eq!(format_time(f64::NAN), "0:00");
    }
}

#[cfg(test)]
mod spotify_tests {
    use super::spotify_track_id;

    #[test]
    fn reads_track_ids_from_spotify_links() {
        assert_eq!(
            spotify_track_id("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT?si=abc"),
            Some("4cOdK2wGLETKBW3PvgPWqT".to_owned())
        );
        assert_eq!(
            spotify_track_id("https://open.spotify.com/intl-de/track/4cOdK2wGLETKBW3PvgPWqT"),
            Some("4cOdK2wGLETKBW3PvgPWqT".to_owned())
        );
        assert_eq!(
            spotify_track_id("https://open.spotify.com/artist/4Z8W4fKeB5YxbusRsdQVPb"),
            None
        );
    }
}
