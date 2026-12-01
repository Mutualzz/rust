use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use libwebrtc::video_frame::native::VideoFrameBufferExt;
use libwebrtc::video_frame::{BoxVideoFrame, VideoBuffer, VideoFormatType, VideoRotation};
use libwebrtc::video_stream::native::NativeVideoStream;
use libwebrtc::video_track::RtcVideoTrack;

const BYTES_PER_PIXEL: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgraFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Default)]
struct LatestFrame {
    generation: u64,
    frame: Option<BoxVideoFrame>,
}

#[derive(Clone, Default)]
pub struct VideoFeed(Arc<Mutex<LatestFrame>>);

impl VideoFeed {
    pub(crate) fn push(&self, frame: BoxVideoFrame) {
        if let Ok(mut latest) = self.0.lock() {
            latest.generation += 1;
            latest.frame = Some(frame);
        }
    }

    pub fn generation(&self) -> u64 {
        self.0.lock().map(|latest| latest.generation).unwrap_or(0)
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        let latest = self.0.lock().ok()?;
        let buffer = &latest.frame.as_ref()?.buffer;
        Some((buffer.width(), buffer.height()))
    }

    pub fn take_newer(&self, seen_generation: u64) -> Option<(u64, BgraFrame)> {
        let latest = self.0.lock().ok()?;
        if latest.generation == seen_generation {
            return None;
        }
        let frame = latest.frame.as_ref()?;
        let bgra = frame_to_bgra(frame.buffer.as_ref())?;
        Some((latest.generation, rotate(bgra, frame.rotation)))
    }
}

fn convert<T: VideoFrameBufferExt>(buffer: &T) -> BgraFrame {
    let width = buffer.width();
    let height = buffer.height();
    let stride = width * BYTES_PER_PIXEL as u32;
    let mut data = vec![0u8; stride as usize * height as usize];
    VideoFrameBufferExt::to_argb(
        buffer,
        VideoFormatType::ARGB,
        &mut data,
        stride,
        width as i32,
        height as i32,
    );
    BgraFrame {
        width,
        height,
        data,
    }
}

pub fn frame_to_bgra(buffer: &dyn VideoBuffer) -> Option<BgraFrame> {
    if buffer.width() == 0 || buffer.height() == 0 {
        return None;
    }
    if let Some(i420) = buffer.as_i420() {
        return Some(convert(i420));
    }
    if let Some(native) = buffer.as_native() {
        return Some(convert(native));
    }
    if let Some(nv12) = buffer.as_nv12() {
        return Some(convert(nv12));
    }
    if let Some(i420a) = buffer.as_i420a() {
        return Some(convert(i420a));
    }
    if let Some(i422) = buffer.as_i422() {
        return Some(convert(i422));
    }
    if let Some(i444) = buffer.as_i444() {
        return Some(convert(i444));
    }
    buffer.as_i010().map(convert)
}

pub fn rotate(frame: BgraFrame, rotation: VideoRotation) -> BgraFrame {
    let turns = match rotation {
        VideoRotation::VideoRotation0 => return frame,
        VideoRotation::VideoRotation90 => 1,
        VideoRotation::VideoRotation180 => 2,
        VideoRotation::VideoRotation270 => 3,
    };
    let width = frame.width as usize;
    let height = frame.height as usize;
    let (out_width, out_height) = if turns % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    };
    let mut data = vec![0u8; frame.data.len()];
    for row in 0..height {
        for column in 0..width {
            let (target_column, target_row) = match turns {
                1 => (height - 1 - row, column),
                2 => (width - 1 - column, height - 1 - row),
                _ => (row, width - 1 - column),
            };
            let source = (row * width + column) * BYTES_PER_PIXEL;
            let target = (target_row * out_width + target_column) * BYTES_PER_PIXEL;
            data[target..target + BYTES_PER_PIXEL]
                .copy_from_slice(&frame.data[source..source + BYTES_PER_PIXEL]);
        }
    }
    BgraFrame {
        width: out_width as u32,
        height: out_height as u32,
        data,
    }
}

pub(crate) async fn pump_frames(track: RtcVideoTrack, feed: VideoFeed) {
    let mut stream = NativeVideoStream::new(track);
    while let Some(frame) = stream.next().await {
        feed.push(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32) -> BgraFrame {
        let data = (0..width * height)
            .flat_map(|index| [index as u8, 0, 0, 255])
            .collect();
        BgraFrame {
            width,
            height,
            data,
        }
    }

    #[test]
    fn quarter_turn_moves_the_first_column_to_the_top_row() {
        let rotated = rotate(frame(3, 2), VideoRotation::VideoRotation90);
        assert_eq!((rotated.width, rotated.height), (2, 3));
        let first_bytes: Vec<u8> = rotated.data.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(first_bytes, [3, 0, 4, 1, 5, 2]);
    }

    #[test]
    fn half_turn_reverses_the_pixels() {
        let rotated = rotate(frame(2, 2), VideoRotation::VideoRotation180);
        let first_bytes: Vec<u8> = rotated.data.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(first_bytes, [3, 2, 1, 0]);
    }

    #[test]
    fn feeds_report_nothing_new_until_a_frame_arrives() {
        let feed = VideoFeed::default();
        assert_eq!(feed.generation(), 0);
        assert!(feed.take_newer(0).is_none());
    }
}
