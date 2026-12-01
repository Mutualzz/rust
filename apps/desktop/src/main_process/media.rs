use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use mutualzz_client::presence::MediaSnapshot;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod mediaremote;
#[cfg(not(any(windows, target_os = "macos")))]
mod mpris;

pub const ARTWORK_SIZE: u32 = 128;
const ARTWORK_JPEG_QUALITY: u8 = 80;
const MAX_THUMBNAIL_BYTES: usize = 8 * 1024 * 1024;
const REPORT_DEBOUNCE: Duration = Duration::from_millis(250);

pub enum MediaUpdate {
    Snapshot(Option<MediaSnapshot>),
    Artwork { track_key: String, jpeg: Vec<u8> },
}

pub fn artwork_from_thumbnail(bytes: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let cropped = image.crop_imm(
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    );
    let resized = cropped
        .resize_exact(
            ARTWORK_SIZE,
            ARTWORK_SIZE,
            image::imageops::FilterType::Lanczos3,
        )
        .into_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, ARTWORK_JPEG_QUALITY)
        .encode_image(&resized)
        .ok()?;
    Some(jpeg)
}

fn accept_thumbnail(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if bytes.is_empty() || bytes.len() > MAX_THUMBNAIL_BYTES {
        return None;
    }
    artwork_from_thumbnail(&bytes)
}

pub fn start_media_watcher() -> UnboundedReceiver<MediaUpdate> {
    let (updates, receiver) = unbounded_channel();
    watch(updates);
    receiver
}

#[cfg(windows)]
fn watch(updates: UnboundedSender<MediaUpdate>) {
    std::thread::Builder::new()
        .name("media-watcher".to_owned())
        .spawn(move || {
            if let Err(error) = native::run(updates) {
                eprintln!("[Media] watcher stopped: {error}");
            }
        })
        .ok();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn watch(updates: UnboundedSender<MediaUpdate>) {
    std::thread::Builder::new()
        .name("media-watcher".to_owned())
        .spawn(move || {
            if let Err(error) = mpris::run(updates) {
                eprintln!("[Media] watcher stopped: {error}");
            }
        })
        .ok();
}

#[cfg(target_os = "macos")]
const MEDIA_REMOTE_LIBRARY: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/libMediaRemoteAdapter.dylib"));

#[cfg(target_os = "macos")]
fn media_remote_library() -> anyhow::Result<std::path::PathBuf> {
    anyhow::ensure!(
        !MEDIA_REMOTE_LIBRARY.is_empty(),
        "this build has no MediaRemote adapter"
    );
    let directory = dirs::cache_dir()
        .ok_or_else(|| anyhow::anyhow!("no cache directory"))?
        .join("Mutualzz");
    std::fs::create_dir_all(&directory)?;
    let library = directory.join("libMediaRemoteAdapter.dylib");
    if std::fs::read(&library).ok().as_deref() != Some(MEDIA_REMOTE_LIBRARY) {
        let temporary = directory.join(format!(
            "libMediaRemoteAdapter-{}.dylib",
            std::process::id()
        ));
        std::fs::write(&temporary, MEDIA_REMOTE_LIBRARY)?;
        std::fs::rename(&temporary, &library)?;
    }
    Ok(library)
}

#[cfg(target_os = "macos")]
fn watch(updates: UnboundedSender<MediaUpdate>) {
    std::thread::Builder::new()
        .name("media-watcher".to_owned())
        .spawn(move || {
            let result =
                media_remote_library().and_then(|library| mediaremote::run(&library, updates));
            if let Err(error) = result {
                eprintln!("[Media] watcher stopped: {error}");
            }
        })
        .ok();
}

fn wait_for_quiet(dirty: &Receiver<()>) -> bool {
    if dirty.recv().is_err() {
        return false;
    }
    loop {
        match dirty.recv_timeout(REPORT_DEBOUNCE) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Timeout) => return true,
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

#[cfg(windows)]
mod native {
    use std::sync::mpsc::{Sender, channel};

    use mutualzz_client::presence::{MediaSnapshot, has_meaningful_change, track_key};
    use tokio::sync::mpsc::UnboundedSender;
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::Interface;

    use super::{MediaUpdate, accept_thumbnail, wait_for_quiet};

    const TICKS_PER_MILLISECOND: i64 = 10_000;
    const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

    struct SessionHandlers {
        session: GlobalSystemMediaTransportControlsSession,
        media_token: i64,
        playback_token: i64,
        timeline_token: i64,
    }

    impl Drop for SessionHandlers {
        fn drop(&mut self) {
            let _ = self.session.RemoveMediaPropertiesChanged(self.media_token);
            let _ = self.session.RemovePlaybackInfoChanged(self.playback_token);
            let _ = self
                .session
                .RemoveTimelinePropertiesChanged(self.timeline_token);
        }
    }

    struct Watcher {
        manager: GlobalSystemMediaTransportControlsSessionManager,
        dirty: Sender<()>,
        handlers: Option<SessionHandlers>,
        last_sent: Option<MediaSnapshot>,
        last_thumbnail_key: Option<String>,
        updates: UnboundedSender<MediaUpdate>,
    }

    fn dirty_handler<
        Sender: windows::core::RuntimeType + 'static,
        Args: windows::core::RuntimeType + 'static,
    >(
        dirty: &std::sync::mpsc::Sender<()>,
    ) -> TypedEventHandler<Sender, Args> {
        let dirty = dirty.clone();
        TypedEventHandler::new(move |_sender, _args| {
            let _ = dirty.send(());
            Ok(())
        })
    }

    fn milliseconds(ticks: i64) -> i64 {
        ticks / TICKS_PER_MILLISECOND
    }

    fn snapshot_of(session: &GlobalSystemMediaTransportControlsSession) -> Option<MediaSnapshot> {
        let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = properties.Title().ok()?.to_string();
        if title.is_empty() {
            return None;
        }
        let artist = properties
            .Artist()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let album = properties
            .AlbumTitle()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let source_app_id = session.SourceAppUserModelId().ok()?.to_string();
        let timeline = session.GetTimelineProperties().ok()?;
        let position_ms = milliseconds(timeline.Position().ok()?.Duration);
        let duration_ms =
            milliseconds(timeline.EndTime().ok()?.Duration - timeline.StartTime().ok()?.Duration);
        let last_updated_ms =
            milliseconds(timeline.LastUpdatedTime().ok()?.UniversalTime - UNIX_EPOCH_TICKS);
        let is_playing = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?
            == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Some(MediaSnapshot {
            track_key: track_key(&source_app_id, &title, &artist, &album),
            source_app_id,
            title,
            artist,
            album,
            position_ms,
            duration_ms,
            is_playing,
            started_at: is_playing.then_some(last_updated_ms - position_ms),
        })
    }

    fn thumbnail_bytes(session: &GlobalSystemMediaTransportControlsSession) -> Option<Vec<u8>> {
        let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let stream = properties
            .Thumbnail()
            .ok()?
            .OpenReadAsync()
            .ok()?
            .join()
            .ok()?;
        let size = u32::try_from(stream.Size().ok()?).ok()?;
        if size == 0 {
            return None;
        }
        let buffer = Buffer::Create(size).ok()?;
        let filled = stream
            .ReadAsync(&buffer, size, InputStreamOptions::None)
            .ok()?
            .join()
            .ok()?;
        let reader = DataReader::FromBuffer(&filled).ok()?;
        let mut bytes = vec![0_u8; reader.UnconsumedBufferLength().ok()? as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(bytes)
    }

    impl Watcher {
        fn watch_session(&mut self, session: Option<&GlobalSystemMediaTransportControlsSession>) {
            let same = match (&self.handlers, session) {
                (Some(handlers), Some(session)) => handlers.session.as_raw() == session.as_raw(),
                (None, None) => true,
                _ => false,
            };
            if same {
                return;
            }
            self.handlers = session.and_then(|session| {
                Some(SessionHandlers {
                    session: session.clone(),
                    media_token: session
                        .MediaPropertiesChanged(&dirty_handler(&self.dirty))
                        .ok()?,
                    playback_token: session
                        .PlaybackInfoChanged(&dirty_handler(&self.dirty))
                        .ok()?,
                    timeline_token: session
                        .TimelinePropertiesChanged(&dirty_handler(&self.dirty))
                        .ok()?,
                })
            });
        }

        fn report_thumbnail(
            &mut self,
            session: &GlobalSystemMediaTransportControlsSession,
            snapshot: Option<&MediaSnapshot>,
        ) {
            let Some(snapshot) = snapshot else {
                self.last_thumbnail_key = None;
                return;
            };
            if self.last_thumbnail_key.as_deref() == Some(snapshot.track_key.as_str()) {
                return;
            }
            let Some(jpeg) = thumbnail_bytes(session).and_then(accept_thumbnail) else {
                return;
            };
            self.last_thumbnail_key = Some(snapshot.track_key.clone());
            let _ = self.updates.send(MediaUpdate::Artwork {
                track_key: snapshot.track_key.clone(),
                jpeg,
            });
        }

        fn report(&mut self) {
            let session = self.manager.GetCurrentSession().ok();
            self.watch_session(session.as_ref());
            let snapshot = session.as_ref().and_then(snapshot_of);
            if let Some(session) = &session {
                self.report_thumbnail(session, snapshot.as_ref());
            } else {
                self.last_thumbnail_key = None;
            }
            if !has_meaningful_change(self.last_sent.as_ref(), snapshot.as_ref()) {
                return;
            }
            self.last_sent = snapshot.clone();
            let _ = self.updates.send(MediaUpdate::Snapshot(snapshot));
        }
    }

    pub fn run(updates: UnboundedSender<MediaUpdate>) -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
        let (dirty, dirty_receiver) = channel();
        manager.CurrentSessionChanged(&dirty_handler(&dirty))?;
        manager.SessionsChanged(&dirty_handler(&dirty))?;
        let mut watcher = Watcher {
            manager,
            dirty,
            handlers: None,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_is_center_cropped_to_128_jpeg() {
        let wide = image::RgbImage::from_pixel(300, 100, image::Rgb([200, 30, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(wide)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let jpeg = artwork_from_thumbnail(&png).expect("encodes");
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!(
            (decoded.width(), decoded.height()),
            (ARTWORK_SIZE, ARTWORK_SIZE)
        );
    }
}
