use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use gpui::{App, Global, Task};
use mutualzz_client::GatewayCommand;
use mutualzz_client::lyrics::{LyricLine, LyricsResult, LyricsTrack, current_lyric, lyrics_track};
use mutualzz_client::presence::PresenceActivity;
use mutualzz_client::query::{QueryKey, QueryOptions};
use tokio::sync::mpsc::UnboundedSender;

use crate::stores::{gateway_requests, query_client};

const MIN_TIMER: Duration = Duration::from_millis(50);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LYRICS_GC_TIME: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
pub struct LyricsStore {
    wanted: RefCell<Vec<LyricsTrack>>,
    next_change_ms: Cell<Option<i64>>,
    commands: Option<UnboundedSender<GatewayCommand>>,
    refresh_at: Option<Instant>,
    refresh_task: Option<Task<()>>,
}

impl Global for LyricsStore {}

pub fn init(cx: &mut App) {
    cx.set_global(LyricsStore::default());
}

pub fn set_commands(commands: UnboundedSender<GatewayCommand>, cx: &mut App) {
    cx.global_mut::<LyricsStore>().commands = Some(commands);
}

fn lyrics_key(track: &LyricsTrack) -> QueryKey {
    QueryKey::new(["lyrics".to_owned(), track.key()])
}

fn lyrics_options() -> QueryOptions {
    QueryOptions {
        gc_time: LYRICS_GC_TIME,
        ..QueryOptions::once()
    }
}

pub fn current_line(activity: &PresenceActivity, cx: &App) -> Option<String> {
    let track = lyrics_track(activity)?;
    let store = cx.try_global::<LyricsStore>()?;
    let key = lyrics_key(&track);
    let Some(lines) = query_client::data::<Option<Vec<LyricLine>>>(&key, cx) else {
        if !query_client::state(&key, cx).is_fetching {
            store.wanted.borrow_mut().push(track);
        }
        return None;
    };
    let lines = lines.as_ref()?;
    let now_ms = chrono::Utc::now().timestamp_millis();
    let lyric = current_lyric(lines, now_ms - track.started_at);
    if let Some(next_in_ms) = lyric.next_in_ms {
        let next = store
            .next_change_ms
            .get()
            .map_or(next_in_ms, |current| current.min(next_in_ms));
        store.next_change_ms.set(Some(next));
    }
    lyric.text
}

fn request(track: LyricsTrack, commands: UnboundedSender<GatewayCommand>, cx: &mut App) {
    query_client::ensure_finished_with_app(
        &lyrics_key(&track),
        lyrics_options(),
        move |cx| {
            let nonce = mutualzz_client::generate_snowflake();
            let receiver = gateway_requests::register(&nonce, cx);
            let _ = commands.send(GatewayCommand::RequestLyrics {
                nonce: nonce.clone(),
                track_name: track.track_name.clone(),
                artist_name: track.artist_name.clone(),
                duration_ms: track.duration_ms,
            });
            async move {
                let response = tokio::time::timeout(REQUEST_TIMEOUT, receiver)
                    .await
                    .ok()
                    .and_then(Result::ok);
                Ok((nonce, response))
            }
        },
        |(nonce, response), cx| {
            gateway_requests::forget(&nonce, cx);
            let response = response?;
            let ok = response
                .get("ok")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            ok.then(|| response.get("lyrics"))
                .flatten()
                .and_then(|lyrics| serde_json::from_value::<LyricsResult>(lyrics.clone()).ok())
                .and_then(|result| result.lines)
        },
        cx,
    );
}

pub fn flush(cx: &mut App) {
    let wanted: Vec<LyricsTrack> = cx
        .global::<LyricsStore>()
        .wanted
        .borrow_mut()
        .drain(..)
        .collect();
    let next_change_ms = cx.global::<LyricsStore>().next_change_ms.take();
    if let Some(commands) = cx.global::<LyricsStore>().commands.clone() {
        for track in wanted {
            request(track, commands.clone(), cx);
        }
    }
    let Some(next_change_ms) = next_change_ms else {
        return;
    };
    let delay = Duration::from_millis(next_change_ms.max(0) as u64).max(MIN_TIMER);
    let due = Instant::now() + delay;
    let store = cx.global_mut::<LyricsStore>();
    if store.refresh_at.is_some_and(|scheduled| scheduled <= due) {
        return;
    }
    store.refresh_at = Some(due);
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        cx.update(|cx| {
            cx.global_mut::<LyricsStore>().refresh_at = None;
            cx.refresh_windows();
        });
    });
    cx.global_mut::<LyricsStore>().refresh_task = Some(task);
}
