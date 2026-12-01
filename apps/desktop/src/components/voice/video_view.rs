use std::cell::RefCell;
use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, ImageSource, ObjectFit, Pixels, RenderImage, Window, div, img,
    prelude::*,
};
use image::{Frame, RgbaImage};
use mutualzz_voice::libwebrtc::video_frame::VideoRotation;
use mutualzz_voice::video::{BgraFrame, VideoFeed, rotate};

thread_local! {
    static DROPPED_FRAMES: RefCell<Vec<Arc<RenderImage>>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
struct VideoViewState {
    generation: u64,
    image: Option<Arc<RenderImage>>,
}

impl Drop for VideoViewState {
    fn drop(&mut self) {
        if let Some(image) = self.image.take() {
            DROPPED_FRAMES.with(|dropped| dropped.borrow_mut().push(image));
        }
    }
}

pub struct VideoViewProps {
    pub id: ElementId,
    pub feed: Option<VideoFeed>,
    pub object_fit: ObjectFit,
    pub mirrored: bool,
    pub tagged_orientation: Option<u16>,
    pub mobile_client: bool,
    pub radius: Pixels,
}

pub fn camera_rotation_degrees(
    tagged_orientation: Option<u16>,
    mobile_client: bool,
    width: u32,
    height: u32,
) -> u16 {
    match tagged_orientation {
        Some(degrees @ (90 | 180 | 270)) => degrees,
        _ if mobile_client && width > 0 && height > 0 && width > height => 90,
        _ => 0,
    }
}

fn rotation_for(degrees: u16) -> VideoRotation {
    match degrees {
        90 => VideoRotation::VideoRotation90,
        180 => VideoRotation::VideoRotation180,
        270 => VideoRotation::VideoRotation270,
        _ => VideoRotation::VideoRotation0,
    }
}

fn render_image(frame: BgraFrame, mirrored: bool) -> Option<Arc<RenderImage>> {
    let BgraFrame {
        width,
        height,
        mut data,
    } = frame;
    if mirrored {
        let row_bytes = width as usize * 4;
        for row in data.chunks_exact_mut(row_bytes) {
            let pixels = row.len() / 4;
            for column in 0..pixels / 2 {
                let left = column * 4;
                let right = (pixels - 1 - column) * 4;
                for byte in 0..4 {
                    row.swap(left + byte, right + byte);
                }
            }
        }
    }
    let buffer = RgbaImage::from_raw(width, height, data)?;
    Some(Arc::new(RenderImage::new([Frame::new(buffer)])))
}

pub fn flush_dropped_frames(window: &mut Window) {
    let dropped = DROPPED_FRAMES.with(|dropped| std::mem::take(&mut *dropped.borrow_mut()));
    for image in dropped {
        let _ = window.drop_image(image);
    }
}

pub fn video_view(props: VideoViewProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state(props.id.clone(), cx, |_window, _cx| {
        VideoViewState::default()
    });
    if let Some(feed) = props.feed.as_ref() {
        let seen = state.read(cx).generation;
        if let Some((generation, frame)) = feed.take_newer(seen) {
            let degrees = camera_rotation_degrees(
                props.tagged_orientation,
                props.mobile_client,
                frame.width,
                frame.height,
            );
            if let Some(image) = render_image(rotate(frame, rotation_for(degrees)), props.mirrored)
            {
                let previous = state.update(cx, |state, _cx| {
                    state.generation = generation;
                    state.image.replace(image)
                });
                if let Some(previous) = previous {
                    let _ = window.drop_image(previous);
                }
            }
        }
        window.request_animation_frame();
    }
    match state.read(cx).image.clone() {
        Some(image) => img(ImageSource::Render(image))
            .size_full()
            .object_fit(props.object_fit)
            .rounded(props.radius)
            .into_any_element(),
        None => div().size_full().into_any_element(),
    }
}

pub fn queue_dropped_image(image: Arc<RenderImage>) {
    DROPPED_FRAMES.with(|dropped| dropped.borrow_mut().push(image));
}

pub fn bgra_image(frame: BgraFrame) -> Option<Arc<RenderImage>> {
    render_image(frame, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_rotation_follows_electron() {
        assert_eq!(camera_rotation_degrees(Some(270), false, 640, 480), 270);
        assert_eq!(camera_rotation_degrees(None, true, 640, 480), 90);
        assert_eq!(camera_rotation_degrees(None, true, 480, 640), 0);
        assert_eq!(camera_rotation_degrees(Some(0), false, 640, 480), 0);
    }

    #[test]
    fn mirroring_reverses_each_row() {
        let frame = BgraFrame {
            width: 2,
            height: 1,
            data: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        let image = render_image(frame, true).expect("image");
        assert_eq!(image.as_bytes(0), Some(&[5, 6, 7, 8, 1, 2, 3, 4][..]));
    }
}
