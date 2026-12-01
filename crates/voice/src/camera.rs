use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use libwebrtc::native::yuv_helper;
use libwebrtc::video_frame::{BoxVideoBuffer, I420Buffer, VideoFrame, VideoRotation};
use libwebrtc::video_source::VideoResolution;
use libwebrtc::video_source::native::NativeVideoSource;
use nokhwa::Camera;
use nokhwa::pixel_format::RgbAFormat;
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, CameraInfo, FrameFormat, RequestedFormat,
    RequestedFormatType,
};

use crate::video::VideoFeed;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraResolution {
    pub width: u32,
    pub height: u32,
}

pub const CALL_RESOLUTION: CameraResolution = CameraResolution {
    width: 1280,
    height: 720,
};
pub const TEST_RESOLUTION: CameraResolution = CameraResolution {
    width: 640,
    height: 480,
};
const PREFERRED_FRAME_RATE: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraDevice {
    pub id: String,
    pub name: String,
}

#[derive(Debug)]
pub struct CameraError(pub String);

impl std::fmt::Display for CameraError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CameraError {}

fn backend() -> ApiBackend {
    nokhwa::native_api_backend().unwrap_or(ApiBackend::Auto)
}

fn camera_device_id(info: &CameraInfo) -> String {
    let misc = info.misc();
    if misc.is_empty() {
        info.index().as_string()
    } else {
        misc
    }
}

pub fn list_cameras() -> Vec<CameraDevice> {
    nokhwa::query(backend())
        .unwrap_or_default()
        .iter()
        .map(|info| CameraDevice {
            id: camera_device_id(info),
            name: info.human_name(),
        })
        .collect()
}

fn camera_index(device_id: Option<&str>) -> CameraIndex {
    let cameras = nokhwa::query(backend()).unwrap_or_default();
    device_id
        .and_then(|device_id| {
            cameras
                .iter()
                .find(|info| device_id_matches(info, device_id))
        })
        .or_else(|| cameras.first())
        .map(|info| info.index().clone())
        .unwrap_or(CameraIndex::Index(0))
}

fn device_id_matches(info: &CameraInfo, device_id: &str) -> bool {
    camera_device_id(info) == device_id
}

fn format_rank(format: FrameFormat) -> i64 {
    match format {
        FrameFormat::NV12 => 0,
        FrameFormat::YUYV => 1,
        FrameFormat::MJPEG => 2,
        FrameFormat::RAWRGB | FrameFormat::RAWBGR => 3,
        FrameFormat::GRAY => 4,
    }
}

pub fn choose_camera_format(
    formats: &[CameraFormat],
    preferred: CameraResolution,
) -> Option<CameraFormat> {
    formats
        .iter()
        .copied()
        .filter(|format| format.format() != FrameFormat::GRAY)
        .min_by_key(|format| {
            let width_gap = (i64::from(format.width()) - i64::from(preferred.width)).abs();
            let height_gap = (i64::from(format.height()) - i64::from(preferred.height)).abs();
            let rate_gap = (i64::from(format.frame_rate()) - PREFERRED_FRAME_RATE).abs();
            (
                width_gap + height_gap,
                rate_gap,
                format_rank(format.format()),
            )
        })
}

fn to_i420(
    width: u32,
    height: u32,
    format: FrameFormat,
    buffer: &nokhwa::Buffer,
) -> Option<I420Buffer> {
    let mut i420 = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = i420.strides();
    let (data_y, data_u, data_v) = i420.data_mut();
    if format == FrameFormat::NV12 {
        let raw = buffer.buffer();
        let luma = (width * height) as usize;
        if raw.len() < luma + luma / 2 {
            return None;
        }
        yuv_helper::nv12_to_i420(
            &raw[..luma],
            width,
            &raw[luma..],
            width,
            data_y,
            stride_y,
            data_u,
            stride_u,
            data_v,
            stride_v,
            width as i32,
            height as i32,
        );
    } else {
        let rgba = buffer.decode_image::<RgbAFormat>().ok()?;
        if rgba.width() != width || rgba.height() != height {
            return None;
        }
        yuv_helper::abgr_to_i420(
            rgba.as_raw(),
            width * 4,
            data_y,
            stride_y,
            data_u,
            stride_u,
            data_v,
            stride_v,
            width as i32,
            height as i32,
        );
    }
    Some(i420)
}

fn open_camera(
    device_id: Option<&str>,
    preferred: CameraResolution,
) -> Result<Camera, CameraError> {
    let mut camera = Camera::new(
        camera_index(device_id),
        RequestedFormat::new::<RgbAFormat>(RequestedFormatType::None),
    )
    .map_err(|error| CameraError(error.to_string()))?;
    if let Some(format) = camera
        .compatible_camera_formats()
        .ok()
        .and_then(|formats| choose_camera_format(&formats, preferred))
    {
        let _ = camera.set_camera_requset(RequestedFormat::new::<RgbAFormat>(
            RequestedFormatType::Exact(format),
        ));
    }
    camera
        .open_stream()
        .map_err(|error| CameraError(error.to_string()))?;
    Ok(camera)
}

pub struct CameraCapture {
    source: NativeVideoSource,
    preview: VideoFeed,
    resolution: CameraResolution,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CameraCapture {
    pub fn start(
        device_id: Option<String>,
        preferred: CameraResolution,
    ) -> Result<Self, CameraError> {
        let source = NativeVideoSource::new(
            VideoResolution {
                width: preferred.width,
                height: preferred.height,
            },
            false,
        );
        let preview = VideoFeed::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (opened_sender, opened) =
            std::sync::mpsc::channel::<Result<CameraResolution, CameraError>>();
        let thread = {
            let source = source.clone();
            let preview = preview.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("mutualzz-camera".to_owned())
                .spawn(move || {
                    let mut camera = match open_camera(device_id.as_deref(), preferred) {
                        Ok(camera) => {
                            let resolution = camera.resolution();
                            let _ = opened_sender.send(Ok(CameraResolution {
                                width: resolution.width(),
                                height: resolution.height(),
                            }));
                            camera
                        }
                        Err(error) => {
                            let _ = opened_sender.send(Err(error));
                            return;
                        }
                    };
                    while !stop.load(Ordering::Relaxed) {
                        let Ok(buffer) = camera.frame() else {
                            continue;
                        };
                        let resolution = buffer.resolution();
                        let Some(i420) = to_i420(
                            resolution.width(),
                            resolution.height(),
                            buffer.source_frame_format(),
                            &buffer,
                        ) else {
                            continue;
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
                            timestamp_us: frame.timestamp_us,
                            frame_metadata: None,
                            buffer: Box::new(frame.buffer) as BoxVideoBuffer,
                        });
                    }
                    let _ = camera.stop_stream();
                })
                .map_err(|error| CameraError(error.to_string()))?
        };
        match opened.recv() {
            Ok(Ok(resolution)) => Ok(Self {
                source,
                preview,
                resolution,
                stop,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(CameraError("camera thread ended".to_owned()))
            }
        }
    }

    pub fn source(&self) -> NativeVideoSource {
        self.source.clone()
    }

    pub fn resolution(&self) -> CameraResolution {
        self.resolution
    }

    pub fn preview(&self) -> VideoFeed {
        self.preview.clone()
    }
}

impl Drop for CameraCapture {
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
    fn closest_to_the_preferred_size_at_thirty_wins_and_nv12_breaks_ties() {
        let formats = [
            CameraFormat::new_from(1920, 1080, FrameFormat::MJPEG, 30),
            CameraFormat::new_from(640, 480, FrameFormat::MJPEG, 30),
            CameraFormat::new_from(640, 480, FrameFormat::NV12, 30),
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 15),
        ];
        let chosen = choose_camera_format(&formats, TEST_RESOLUTION).expect("format");
        assert_eq!(chosen.format(), FrameFormat::NV12);
        assert_eq!(
            (chosen.width(), chosen.height(), chosen.frame_rate()),
            (640, 480, 30)
        );
        assert_eq!(choose_camera_format(&[], TEST_RESOLUTION), None);

        let call_formats = [
            CameraFormat::new_from(1920, 1080, FrameFormat::MJPEG, 30),
            CameraFormat::new_from(1280, 720, FrameFormat::YUYV, 10),
            CameraFormat::new_from(1280, 720, FrameFormat::MJPEG, 30),
            CameraFormat::new_from(640, 480, FrameFormat::NV12, 30),
        ];
        let chosen = choose_camera_format(&call_formats, CALL_RESOLUTION).expect("format");
        assert_eq!(
            (chosen.width(), chosen.height(), chosen.frame_rate()),
            (1280, 720, 30)
        );
    }
}
