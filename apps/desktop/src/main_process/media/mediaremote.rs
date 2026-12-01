use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use mutualzz_client::presence::{MediaSnapshot, find_media_app, has_meaningful_change, track_key};
use serde_json::{Map, Value};
use tokio::sync::mpsc::UnboundedSender;

use super::{MediaUpdate, accept_thumbnail, wait_for_quiet};

const PERL_PATH: &str = "/usr/bin/perl";
const STREAM_SCRIPT: &str = include_str!("../../../native/mediaremote/stream.pl");
const MICROSECONDS_PER_MILLISECOND: i64 = 1000;
const MAX_LOGGED_ERRORS: usize = 5;

type Payload = Map<String, Value>;

fn apply_line(payload: &mut Payload, line: &str) -> bool {
    let Ok(Value::Object(mut message)) = serde_json::from_str::<Value>(line) else {
        return false;
    };
    if message.get("type").and_then(Value::as_str) != Some("data") {
        return false;
    }
    let is_diff = message.get("diff").and_then(Value::as_bool) == Some(true);
    let Some(Value::Object(update)) = message.remove("payload") else {
        return false;
    };
    if is_diff {
        payload.extend(update);
    } else {
        *payload = update;
    }
    true
}

fn text(payload: &Payload, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn milliseconds(payload: &Payload, key: &str) -> Option<i64> {
    let value = payload.get(key)?;
    let microseconds = value
        .as_i64()
        .or_else(|| value.as_f64().map(|microseconds| microseconds as i64))?;
    Some(microseconds / MICROSECONDS_PER_MILLISECOND)
}

fn snapshot_of(payload: &Payload, now_ms: i64) -> Option<MediaSnapshot> {
    let title = text(payload, "title").filter(|title| !title.is_empty())?;
    let source_app_id = text(payload, "parentApplicationBundleIdentifier")
        .or_else(|| text(payload, "bundleIdentifier"))
        .unwrap_or_default();
    let artist = text(payload, "artist").unwrap_or_default();
    let album = text(payload, "album").unwrap_or_default();
    let is_playing = payload.get("playing").and_then(Value::as_bool) == Some(true);
    let elapsed_ms = milliseconds(payload, "elapsedTimeMicros").unwrap_or_default();
    let measured_at = milliseconds(payload, "timestampEpochMicros").unwrap_or(now_ms);
    let started_at = is_playing.then_some(measured_at - elapsed_ms);
    Some(MediaSnapshot {
        track_key: track_key(&source_app_id, &title, &artist, &album),
        source_app_id,
        title,
        artist,
        album,
        position_ms: started_at.map_or(elapsed_ms, |started_at| now_ms - started_at),
        duration_ms: milliseconds(payload, "durationMicros").unwrap_or_default(),
        is_playing,
        started_at,
    })
}

fn artwork_bytes(payload: &Payload) -> Option<Vec<u8>> {
    let encoded = payload.get("artworkData")?.as_str()?;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

struct Watcher {
    payload: Arc<Mutex<Payload>>,
    last_sent: Option<MediaSnapshot>,
    last_thumbnail_key: Option<String>,
    updates: UnboundedSender<MediaUpdate>,
}

impl Watcher {
    fn report_thumbnail(&mut self, payload: &Payload, snapshot: Option<&MediaSnapshot>) {
        let Some(snapshot) = snapshot else {
            self.last_thumbnail_key = None;
            return;
        };
        if self.last_thumbnail_key.as_ref() == Some(&snapshot.track_key)
            || find_media_app(&snapshot.source_app_id).is_none()
        {
            return;
        }
        let Some(jpeg) = artwork_bytes(payload).and_then(accept_thumbnail) else {
            return;
        };
        self.last_thumbnail_key = Some(snapshot.track_key.clone());
        let _ = self.updates.send(MediaUpdate::Artwork {
            track_key: snapshot.track_key.clone(),
            jpeg,
        });
    }

    fn report(&mut self) {
        let payload = self
            .payload
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let snapshot = snapshot_of(&payload, now_ms());
        self.report_thumbnail(&payload, snapshot.as_ref());
        if !has_meaningful_change(self.last_sent.as_ref(), snapshot.as_ref()) {
            return;
        }
        self.last_sent = snapshot.clone();
        let _ = self.updates.send(MediaUpdate::Snapshot(snapshot));
    }
}

struct Stream(Child);

impl Drop for Stream {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_stream(library: &Path) -> std::io::Result<Stream> {
    Command::new(PERL_PATH)
        .args(["-e", STREAM_SCRIPT])
        .arg(library)
        .env("MEDIAREMOTEADAPTER_OPTION_micros", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map(Stream)
}

fn read_payloads(
    output: impl std::io::Read + Send + 'static,
    payload: Arc<Mutex<Payload>>,
    dirty: Sender<()>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("media-lines".to_owned())
        .spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let changed = apply_line(
                    &mut payload.lock().unwrap_or_else(PoisonError::into_inner),
                    &line,
                );
                if changed && dirty.send(()).is_err() {
                    return;
                }
            }
        })
        .map(|_thread| ())
}

fn log_errors(errors: impl std::io::Read + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("media-errors".to_owned())
        .spawn(move || {
            for (index, line) in BufReader::new(errors)
                .lines()
                .map_while(Result::ok)
                .enumerate()
            {
                if index < MAX_LOGGED_ERRORS {
                    eprintln!("[Media] MediaRemote: {line}");
                }
            }
        })
        .map(|_thread| ())
}

pub fn run(library: &Path, updates: UnboundedSender<MediaUpdate>) -> anyhow::Result<()> {
    let mut stream = start_stream(library)?;
    let payload = Arc::new(Mutex::new(Payload::new()));
    let (dirty, dirty_receiver) = channel();
    if let Some(output) = stream.0.stdout.take() {
        read_payloads(output, payload.clone(), dirty)?;
    }
    if let Some(errors) = stream.0.stderr.take() {
        log_errors(errors)?;
    }
    let mut watcher = Watcher {
        payload,
        last_sent: None,
        last_thumbnail_key: None,
        updates,
    };
    while wait_for_quiet(&dirty_receiver) {
        if watcher.updates.is_closed() {
            return Ok(());
        }
        watcher.report();
    }
    let _ = watcher.updates.send(MediaUpdate::Snapshot(None));
    anyhow::bail!("MediaRemote stopped: {:?}", stream.0.try_wait())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYING: &str = r#"{"type":"data","diff":false,"payload":{"bundleIdentifier":"com.spotify.client","playing":true,"title":"Song","artist":"Artist","album":"Album","durationMicros":200000000,"elapsedTimeMicros":5000000,"timestampEpochMicros":1000000000}}"#;

    #[test]
    fn full_lines_replace_and_diffs_merge() {
        let mut payload = Payload::new();
        assert!(apply_line(&mut payload, PLAYING));
        let snapshot = snapshot_of(&payload, 1_010_000).unwrap();
        assert_eq!(snapshot.started_at, Some(995_000));
        assert_eq!(snapshot.position_ms, 15_000);
        assert_eq!(snapshot.duration_ms, 200_000);
        assert!(find_media_app(&snapshot.source_app_id).is_some());

        assert!(apply_line(
            &mut payload,
            r#"{"type":"data","diff":true,"payload":{"playing":false,"album":null,"elapsedTimeMicros":9000000}}"#,
        ));
        let paused = snapshot_of(&payload, 1_020_000).unwrap();
        assert_eq!(paused.title, "Song");
        assert_eq!(paused.album, "");
        assert_eq!(paused.position_ms, 9_000);
        assert_eq!(paused.started_at, None);

        assert!(apply_line(
            &mut payload,
            r#"{"type":"data","diff":false,"payload":{}}"#,
        ));
        assert_eq!(snapshot_of(&payload, 0), None);
        assert!(!apply_line(&mut payload, "not json"));
    }

    #[test]
    fn browser_tabs_belong_to_the_browser() {
        let mut payload = Payload::new();
        apply_line(
            &mut payload,
            r#"{"type":"data","diff":false,"payload":{"bundleIdentifier":"com.apple.WebKit.GPU","parentApplicationBundleIdentifier":"com.apple.Safari","playing":true,"title":"Video"}}"#,
        );
        let snapshot = snapshot_of(&payload, 10).unwrap();
        assert_eq!(snapshot.source_app_id, "com.apple.Safari");
        assert_eq!(snapshot.started_at, Some(10));
        assert_eq!(find_media_app(&snapshot.source_app_id), None);
    }
}
