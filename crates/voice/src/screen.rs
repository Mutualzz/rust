use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use libwebrtc::desktop_capturer::{
    CaptureError, CaptureSource, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
    DesktopFrame,
};
use libwebrtc::native::yuv_helper;
use libwebrtc::video_frame::{BoxVideoBuffer, I420Buffer, VideoFrame, VideoRotation};
use libwebrtc::video_source::VideoResolution;
use libwebrtc::video_source::native::NativeVideoSource;

use crate::video::{BgraFrame, VideoFeed, frame_to_bgra};

const SCREEN_PREFIX: &str = "screen:";
const WINDOW_PREFIX: &str = "window:";
const THUMBNAIL_WIDTH: u32 = 320;
const THUMBNAIL_HEIGHT: u32 = 180;
const SOURCE_FRAME_RATE: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualityPreset {
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub max_frame_rate: u32,
}

pub fn quality_preset(quality: &str) -> QualityPreset {
    let sized = |max_width, max_height, max_frame_rate| QualityPreset {
        max_width: Some(max_width),
        max_height: Some(max_height),
        max_frame_rate,
    };
    match quality {
        "720p15" => sized(1280, 720, 15),
        "720p30" => sized(1280, 720, 30),
        "1080p60" => sized(1920, 1080, 60),
        "source" => QualityPreset {
            max_width: None,
            max_height: None,
            max_frame_rate: SOURCE_FRAME_RATE,
        },
        _ => sized(1920, 1080, 30),
    }
}

pub fn quality_bitrates(quality: &str) -> (u32, u32) {
    match quality {
        "720p15" => (800, 2500),
        "720p30" => (1200, 4000),
        "1080p60" => (2500, 12000),
        "source" => (2500, 16000),
        _ => (1500, 8000),
    }
}

pub fn fit_within(
    width: u32,
    height: u32,
    max_width: Option<u32>,
    max_height: Option<u32>,
) -> (u32, u32) {
    let width_ratio = max_width.map_or(1.0, |max| f64::from(max) / f64::from(width.max(1)));
    let height_ratio = max_height.map_or(1.0, |max| f64::from(max) / f64::from(height.max(1)));
    let ratio = width_ratio.min(height_ratio).min(1.0);
    let even = |value: f64| ((value.round() as u32).max(2)) & !1;
    (
        even(f64::from(width) * ratio),
        even(f64::from(height) * ratio),
    )
}

pub fn is_screen_source(source_id: &str) -> bool {
    source_id.starts_with(SCREEN_PREFIX)
}

pub fn screen_names(count: usize) -> Vec<String> {
    if count == 1 {
        return vec!["Entire screen".to_owned()];
    }
    (1..=count).map(|index| format!("Screen {index}")).collect()
}

#[derive(Debug, Clone)]
pub struct ScreenSource {
    pub id: String,
    pub name: String,
    pub thumbnail: Option<BgraFrame>,
}

fn source_type(source_id: &str) -> Option<(DesktopCaptureSourceType, u64)> {
    if let Some(id) = source_id.strip_prefix(SCREEN_PREFIX) {
        return id
            .parse()
            .ok()
            .map(|id| (DesktopCaptureSourceType::Screen, id));
    }
    source_id
        .strip_prefix(WINDOW_PREFIX)
        .and_then(|id| id.parse().ok())
        .map(|id| (DesktopCaptureSourceType::Window, id))
}

fn capturer(source_type: DesktopCaptureSourceType) -> Option<DesktopCapturer> {
    let mut options = DesktopCapturerOptions::new(source_type);
    options.set_include_cursor(true);
    DesktopCapturer::new(options)
}

fn frame_to_i420(
    frame: &DesktopFrame,
    max_width: Option<u32>,
    max_height: Option<u32>,
) -> Option<I420Buffer> {
    let width = u32::try_from(frame.width())
        .ok()
        .filter(|width| *width > 0)?;
    let height = u32::try_from(frame.height())
        .ok()
        .filter(|height| *height > 0)?;
    let even_width = width & !1;
    let even_height = height & !1;
    let mut i420 = I420Buffer::new(even_width, even_height);
    let (stride_y, stride_u, stride_v) = i420.strides();
    let (data_y, data_u, data_v) = i420.data_mut();
    yuv_helper::argb_to_i420(
        frame.data(),
        frame.stride(),
        data_y,
        stride_y,
        data_u,
        stride_u,
        data_v,
        stride_v,
        even_width as i32,
        even_height as i32,
    );
    let (target_width, target_height) = fit_within(even_width, even_height, max_width, max_height);
    if (target_width, target_height) == (even_width, even_height) {
        return Some(i420);
    }
    Some(i420.scale(target_width as i32, target_height as i32))
}

fn grab_one(capturer: &mut DesktopCapturer, source: CaptureSource) -> Option<BgraFrame> {
    let thumbnail: Arc<Mutex<Option<BgraFrame>>> = Arc::default();
    let slot = thumbnail.clone();
    capturer.start_capture(Some(source), move |result| {
        let Ok(frame) = result else {
            return;
        };
        let Some(i420) = frame_to_i420(&frame, Some(THUMBNAIL_WIDTH), Some(THUMBNAIL_HEIGHT))
        else {
            return;
        };
        if let Ok(mut slot) = slot.lock() {
            *slot = frame_to_bgra(&i420);
        }
    });
    capturer.capture_frame();
    thumbnail.lock().ok().and_then(|mut slot| slot.take())
}

fn sources_of(source_type: DesktopCaptureSourceType) -> Vec<ScreenSource> {
    let Some(lister) = capturer(source_type) else {
        return Vec::new();
    };
    let list = lister.get_source_list();
    let names = match source_type {
        DesktopCaptureSourceType::Screen => screen_names(list.len()),
        _ => list.iter().map(CaptureSource::title).collect(),
    };
    let prefix = match source_type {
        DesktopCaptureSourceType::Screen => SCREEN_PREFIX,
        _ => WINDOW_PREFIX,
    };
    list.into_iter()
        .zip(names)
        .filter(|(_source, name)| !name.trim().is_empty())
        .map(|(source, name)| {
            let thumbnail = capturer(source_type)
                .and_then(|mut grabber| grab_one(&mut grabber, source.clone()));
            ScreenSource {
                id: format!("{prefix}{}", source.id()),
                name,
                thumbnail,
            }
        })
        .collect()
}

pub fn list_sources() -> Vec<ScreenSource> {
    let mut sources = sources_of(DesktopCaptureSourceType::Screen);
    sources.extend(sources_of(DesktopCaptureSourceType::Window));
    sources
}

#[derive(Debug)]
pub struct ScreenError(pub String);

impl std::fmt::Display for ScreenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ScreenError {}

pub struct ScreenCapture {
    source: NativeVideoSource,
    preview: VideoFeed,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ScreenCapture {
    pub fn start(
        source_id: &str,
        quality: &str,
        on_end: impl FnOnce() + Send + 'static,
    ) -> Result<Self, ScreenError> {
        let (source_type, id) = source_type(source_id)
            .ok_or_else(|| ScreenError(format!("unknown source {source_id}")))?;
        let preset = quality_preset(quality);
        let source = NativeVideoSource::new(
            VideoResolution {
                width: preset.max_width.unwrap_or(1920),
                height: preset.max_height.unwrap_or(1080),
            },
            true,
        );
        let preview = VideoFeed::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (opened_sender, opened) = std::sync::mpsc::channel::<Result<(), ScreenError>>();
        let thread = {
            let source = source.clone();
            let preview = preview.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("mutualzz-screen".to_owned())
                .spawn(move || {
                    let Some(mut capturer) = capturer(source_type) else {
                        let _ =
                            opened_sender.send(Err(ScreenError("capturer unavailable".to_owned())));
                        return;
                    };
                    let Some(capture_source) = capturer
                        .get_source_list()
                        .into_iter()
                        .find(|candidate| candidate.id() == id)
                    else {
                        let _ = opened_sender.send(Err(ScreenError("source not found".to_owned())));
                        return;
                    };
                    let ended = Arc::new(AtomicBool::new(false));
                    let frame_ended = ended.clone();
                    capturer.start_capture(Some(capture_source), move |result| match result {
                        Ok(frame) => {
                            let Some(i420) =
                                frame_to_i420(&frame, preset.max_width, preset.max_height)
                            else {
                                return;
                            };
                            let frame = VideoFrame {
                                rotation: VideoRotation::VideoRotation0,
                                timestamp_us: 0,
                                frame_metadata: None,
                                buffer: i420,
                            };
                            source.capture_frame(&frame);
                            preview.push(VideoFrame {
                                rotation: frame.rotation,
                                timestamp_us: 0,
                                frame_metadata: None,
                                buffer: Box::new(frame.buffer) as BoxVideoBuffer,
                            });
                        }
                        Err(CaptureError::Permanent) => frame_ended.store(true, Ordering::Relaxed),
                        Err(CaptureError::Temporary) => {}
                    });
                    let _ = opened_sender.send(Ok(()));
                    let interval =
                        Duration::from_secs_f64(1.0 / f64::from(preset.max_frame_rate.max(1)));
                    let mut on_end = Some(on_end);
                    while !stop.load(Ordering::Relaxed) {
                        let started = Instant::now();
                        capturer.capture_frame();
                        if ended.load(Ordering::Relaxed) {
                            if let Some(on_end) = on_end.take() {
                                on_end();
                            }
                            break;
                        }
                        if let Some(remaining) = interval.checked_sub(started.elapsed()) {
                            std::thread::sleep(remaining);
                        }
                    }
                })
                .map_err(|error| ScreenError(error.to_string()))?
        };
        match opened.recv() {
            Ok(Ok(())) => Ok(Self {
                source,
                preview,
                stop,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(ScreenError("screen thread ended".to_owned()))
            }
        }
    }

    pub fn source(&self) -> NativeVideoSource {
        self.source.clone()
    }

    pub fn preview(&self) -> VideoFeed {
        self.preview.clone()
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_bitrates_match_electron() {
        assert_eq!(
            quality_preset("720p15"),
            QualityPreset {
                max_width: Some(1280),
                max_height: Some(720),
                max_frame_rate: 15
            }
        );
        assert_eq!(quality_preset("source").max_width, None);
        assert_eq!(quality_preset("unknown"), quality_preset("1080p30"));
        assert_eq!(quality_bitrates("1080p30"), (1500, 8000));
        assert_eq!(quality_bitrates("source"), (2500, 16000));
    }

    #[test]
    fn frames_shrink_to_fit_and_keep_even_sizes() {
        assert_eq!(fit_within(3840, 2160, Some(1920), Some(1080)), (1920, 1080));
        assert_eq!(fit_within(2560, 1440, Some(1280), Some(720)), (1280, 720));
        assert_eq!(fit_within(1280, 1024, Some(1920), Some(1080)), (1280, 1024));
        assert_eq!(fit_within(3441, 1441, None, None), (3440, 1440));
    }

    #[test]
    fn screens_are_named_like_chromium() {
        assert_eq!(screen_names(1), ["Entire screen"]);
        assert_eq!(screen_names(2), ["Screen 1", "Screen 2"]);
        assert!(is_screen_source("screen:4"));
        assert!(!is_screen_source("window:4"));
        assert_eq!(source_type("window:12").map(|(_kind, id)| id), Some(12));
    }
}
