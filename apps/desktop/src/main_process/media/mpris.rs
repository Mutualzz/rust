use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use mutualzz_client::presence::{MediaSnapshot, find_media_app, has_meaningful_change, track_key};
use tokio::sync::mpsc::UnboundedSender;
use url::Url;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator, Proxy, proxy};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{MatchRule, message};

use super::{MAX_THUMBNAIL_BYTES, MediaUpdate, accept_thumbnail, wait_for_quiet};
use crate::main_process::session_bus::session_bus;

const NAME_PREFIX: &str = "org.mpris.MediaPlayer2.";
const PROXY_PLAYER: &str = "org.mpris.MediaPlayer2.playerctld";
const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const BUS_NAME: &str = "org.freedesktop.DBus";
const MICROSECONDS_PER_MILLISECOND: i64 = 1000;
const ARTWORK_TIMEOUT: Duration = Duration::from_secs(10);

type Metadata = HashMap<String, OwnedValue>;

#[derive(Debug, Clone, PartialEq)]
struct Track {
    title: String,
    artist: String,
    album: String,
    duration_ms: i64,
    artwork_url: Option<String>,
}

#[derive(Debug, Clone)]
struct PlayerState {
    bus_name: String,
    snapshot: MediaSnapshot,
    artwork_url: Option<String>,
}

fn text(metadata: &Metadata, key: &str) -> String {
    metadata
        .get(key)
        .and_then(|value| value.downcast_ref::<&str>().ok())
        .unwrap_or_default()
        .to_owned()
}

fn text_list(metadata: &Metadata, key: &str) -> String {
    let Some(value) = metadata.get(key) else {
        return String::new();
    };
    match &**value {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.downcast_ref::<&str>().ok())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Str(single) => single.as_str().to_owned(),
        _ => String::new(),
    }
}

fn microseconds(metadata: &Metadata, key: &str) -> i64 {
    metadata
        .get(key)
        .and_then(|value| match &**value {
            Value::I64(length) => Some(*length),
            Value::U64(length) => i64::try_from(*length).ok(),
            Value::I32(length) => Some(i64::from(*length)),
            Value::U32(length) => Some(i64::from(*length)),
            Value::F64(length) => Some(*length as i64),
            _ => None,
        })
        .unwrap_or_default()
}

fn track_from(metadata: &Metadata) -> Option<Track> {
    let title = text(metadata, "xesam:title");
    if title.is_empty() {
        return None;
    }
    Some(Track {
        title,
        artist: text_list(metadata, "xesam:artist"),
        album: text(metadata, "xesam:album"),
        duration_ms: microseconds(metadata, "mpris:length") / MICROSECONDS_PER_MILLISECOND,
        artwork_url: Some(text(metadata, "mpris:artUrl")).filter(|url| !url.is_empty()),
    })
}

fn snapshot_of(
    source_app_id: String,
    track: &Track,
    position_ms: i64,
    is_playing: bool,
    now_ms: i64,
) -> MediaSnapshot {
    MediaSnapshot {
        track_key: track_key(&source_app_id, &track.title, &track.artist, &track.album),
        source_app_id,
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        position_ms,
        duration_ms: track.duration_ms,
        is_playing,
        started_at: is_playing.then_some(now_ms - position_ms),
    }
}

fn current_player<'players>(
    players: &'players [PlayerState],
    previous: Option<&str>,
) -> Option<&'players PlayerState> {
    players.iter().max_by_key(|player| {
        (
            player.snapshot.is_playing,
            find_media_app(&player.snapshot.source_app_id).is_some(),
            previous == Some(player.bus_name.as_str()),
        )
    })
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

fn uncached_proxy<'proxy>(
    bus: &Connection,
    bus_name: &'proxy str,
    interface: &'proxy str,
) -> zbus::Result<Proxy<'proxy>> {
    proxy::Builder::new(bus)
        .destination(bus_name)?
        .path(PATH)?
        .interface(interface)?
        .cache_properties(CacheProperties::No)
        .build()
}

fn player_state(bus: &Connection, bus_name: &str) -> Option<PlayerState> {
    let player = uncached_proxy(bus, bus_name, PLAYER_INTERFACE).ok()?;
    let track = track_from(&player.get_property::<Metadata>("Metadata").ok()?)?;
    let is_playing = player
        .get_property::<String>("PlaybackStatus")
        .is_ok_and(|status| status == "Playing");
    let position_ms =
        player.get_property::<i64>("Position").unwrap_or_default() / MICROSECONDS_PER_MILLISECOND;
    let source_app_id = uncached_proxy(bus, bus_name, ROOT_INTERFACE)
        .and_then(|root| root.get_property::<String>("Identity"))
        .ok()
        .filter(|identity| !identity.is_empty())
        .unwrap_or_else(|| bus_name.trim_start_matches(NAME_PREFIX).to_owned());
    Some(PlayerState {
        bus_name: bus_name.to_owned(),
        snapshot: snapshot_of(source_app_id, &track, position_ms, is_playing, now_ms()),
        artwork_url: track.artwork_url,
    })
}

fn players(bus: &Connection) -> Vec<PlayerState> {
    let Ok(names) = DBusProxy::new(bus).and_then(|proxy| Ok(proxy.list_names()?)) else {
        return Vec::new();
    };
    names
        .iter()
        .map(|name| name.as_str())
        .filter(|name| name.starts_with(NAME_PREFIX) && *name != PROXY_PLAYER)
        .filter_map(|name| player_state(bus, name))
        .collect()
}

fn artwork_bytes(runtime: &tokio::runtime::Runtime, artwork_url: &str) -> Option<Vec<u8>> {
    if let Some(data) = artwork_url.strip_prefix("data:") {
        let (_header, encoded) = data.split_once(";base64,")?;
        return base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok();
    }
    let url = Url::parse(artwork_url).ok()?;
    match url.scheme() {
        "file" => {
            let path = url.to_file_path().ok()?;
            let size = std::fs::metadata(&path).ok()?.len();
            (size <= MAX_THUMBNAIL_BYTES as u64)
                .then(|| std::fs::read(path).ok())
                .flatten()
        }
        "https" => runtime.block_on(async {
            tokio::time::timeout(
                ARTWORK_TIMEOUT,
                mutualzz_client::download::download_public(url.as_str(), MAX_THUMBNAIL_BYTES),
            )
            .await
            .ok()?
            .ok()
        }),
        _ => None,
    }
}

fn forward_signals(bus: &Connection, rule: MatchRule<'static>, dirty: Sender<()>) {
    let bus = bus.clone();
    let _ = std::thread::Builder::new()
        .name("media-signals".to_owned())
        .spawn(move || {
            let Ok(messages) = MessageIterator::for_match_rule(rule, &bus, None) else {
                return;
            };
            for _message in messages.flatten() {
                if dirty.send(()).is_err() {
                    return;
                }
            }
        });
}

fn signal_rules() -> zbus::Result<[MatchRule<'static>; 3]> {
    Ok([
        MatchRule::builder()
            .msg_type(message::Type::Signal)
            .interface(PROPERTIES_INTERFACE)?
            .path(PATH)?
            .build(),
        MatchRule::builder()
            .msg_type(message::Type::Signal)
            .interface(PLAYER_INTERFACE)?
            .path(PATH)?
            .build(),
        MatchRule::builder()
            .msg_type(message::Type::Signal)
            .sender(BUS_NAME)?
            .interface(BUS_NAME)?
            .member("NameOwnerChanged")?
            .arg0ns(ROOT_INTERFACE)?
            .build(),
    ])
}

struct Watcher {
    bus: Connection,
    runtime: tokio::runtime::Runtime,
    current: Option<String>,
    last_sent: Option<MediaSnapshot>,
    last_thumbnail_key: Option<String>,
    updates: UnboundedSender<MediaUpdate>,
}

impl Watcher {
    fn report_thumbnail(&mut self, player: Option<&PlayerState>) {
        let Some(player) = player else {
            self.last_thumbnail_key = None;
            return;
        };
        let key = &player.snapshot.track_key;
        if self.last_thumbnail_key.as_ref() == Some(key) {
            return;
        }
        let Some(jpeg) = player
            .artwork_url
            .as_deref()
            .filter(|_url| find_media_app(&player.snapshot.source_app_id).is_some())
            .and_then(|url| artwork_bytes(&self.runtime, url))
            .and_then(accept_thumbnail)
        else {
            return;
        };
        self.last_thumbnail_key = Some(key.clone());
        let _ = self.updates.send(MediaUpdate::Artwork {
            track_key: key.clone(),
            jpeg,
        });
    }

    fn report(&mut self) {
        let players = players(&self.bus);
        let player = current_player(&players, self.current.as_deref()).cloned();
        self.current = player.as_ref().map(|player| player.bus_name.clone());
        self.report_thumbnail(player.as_ref());
        let snapshot = player.map(|player| player.snapshot);
        if !has_meaningful_change(self.last_sent.as_ref(), snapshot.as_ref()) {
            return;
        }
        self.last_sent = snapshot.clone();
        let _ = self.updates.send(MediaUpdate::Snapshot(snapshot));
    }
}

pub fn run(updates: UnboundedSender<MediaUpdate>) -> anyhow::Result<()> {
    let Some(bus) = session_bus() else {
        return Ok(());
    };
    let (dirty, dirty_receiver) = channel();
    for rule in signal_rules()? {
        forward_signals(&bus, rule, dirty.clone());
    }
    drop(dirty);
    let mut watcher = Watcher {
        bus,
        runtime: tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?,
        current: None,
        last_sent: None,
        last_thumbnail_key: None,
        updates,
    };
    watcher.report();
    while wait_for_quiet(&dirty_receiver) {
        if watcher.updates.is_closed() {
            break;
        }
        watcher.report();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(value: Value<'static>) -> OwnedValue {
        OwnedValue::try_from(value).expect("owned value")
    }

    fn metadata() -> Metadata {
        HashMap::from([
            ("xesam:title".to_owned(), owned(Value::from("Song"))),
            (
                "xesam:artist".to_owned(),
                owned(Value::from(vec!["One", "Two"])),
            ),
            ("xesam:album".to_owned(), owned(Value::from("Album"))),
            ("mpris:length".to_owned(), owned(Value::U64(266_826_000))),
            (
                "mpris:artUrl".to_owned(),
                owned(Value::from("https://i.scdn.co/image/cover")),
            ),
        ])
    }

    fn player(bus_name: &str, source_app_id: &str, is_playing: bool) -> PlayerState {
        let track = track_from(&metadata()).expect("track");
        PlayerState {
            bus_name: bus_name.to_owned(),
            snapshot: snapshot_of(source_app_id.to_owned(), &track, 0, is_playing, 0),
            artwork_url: None,
        }
    }

    #[test]
    fn metadata_becomes_a_track() {
        let track = track_from(&metadata()).expect("track");
        assert_eq!(track.title, "Song");
        assert_eq!(track.artist, "One, Two");
        assert_eq!(track.album, "Album");
        assert_eq!(track.duration_ms, 266_826);
        assert_eq!(
            track.artwork_url.as_deref(),
            Some("https://i.scdn.co/image/cover")
        );
        assert_eq!(track_from(&Metadata::new()), None);
    }

    #[test]
    fn the_start_time_is_only_known_while_playing() {
        let track = track_from(&metadata()).expect("track");
        let playing = snapshot_of("Spotify".to_owned(), &track, 5_000, true, 100_000);
        assert_eq!(playing.started_at, Some(95_000));
        let paused = snapshot_of("Spotify".to_owned(), &track, 5_000, false, 100_000);
        assert_eq!(paused.started_at, None);
    }

    #[test]
    fn playing_music_apps_win_over_browsers_and_paused_players() {
        let players = [
            player("chromium", "Chromium", true),
            player("spotify", "Spotify", true),
            player("tidal", "TIDAL Hi-Fi", false),
        ];
        let current = current_player(&players, Some("tidal")).expect("player");
        assert_eq!(current.bus_name, "spotify");
        let paused = [
            player("spotify", "Spotify", false),
            player("tidal", "TIDAL Hi-Fi", false),
        ];
        let current = current_player(&paused, Some("spotify")).expect("player");
        assert_eq!(current.bus_name, "spotify");
    }
}
