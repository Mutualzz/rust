use std::sync::Arc;

use gpui::{
    App, ElementId, ImageSource, ObjectFit, Refineable, RenderImage, SharedString, StyleRefinement,
    Window, div, img, prelude::*,
};
use mutualzz_client::profile::image::is_profile_image_video_url;

use crate::components::voice::video_view::{bgra_image, queue_dropped_image};
use crate::utils::looping_video::LoopingVideo;

struct VideoState {
    url: SharedString,
    video: LoopingVideo,
    generation: u64,
    image: Option<Arc<RenderImage>>,
}

impl VideoState {
    fn new(url: SharedString) -> Self {
        Self {
            video: LoopingVideo::start(url.to_string()),
            url,
            generation: 0,
            image: None,
        }
    }
}

impl Drop for VideoState {
    fn drop(&mut self) {
        if let Some(image) = self.image.take() {
            queue_dropped_image(image);
        }
    }
}

#[derive(IntoElement)]
pub struct ProfileMedia {
    id: ElementId,
    url: SharedString,
    object_fit: ObjectFit,
    style: StyleRefinement,
}

impl ProfileMedia {
    pub fn new(id: impl Into<ElementId>, url: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            url: url.into(),
            object_fit: ObjectFit::Cover,
            style: StyleRefinement::default(),
        }
    }

    pub fn object_fit(mut self, object_fit: ObjectFit) -> Self {
        self.object_fit = object_fit;
        self
    }
}

impl Styled for ProfileMedia {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn current_video_frame(
    id: ElementId,
    url: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let state = window.use_keyed_state(id, cx, |_window, _cx| VideoState::new(url.clone()));
    if state.read(cx).url != *url {
        state.update(cx, |state, _cx| *state = VideoState::new(url.clone()));
    }
    let seen = state.read(cx).generation;
    let newer = state.read(cx).video.take_newer(seen);
    if let Some((generation, frame)) = newer {
        let image = bgra_image(frame);
        let previous = state.update(cx, |state, _cx| {
            state.generation = generation;
            match image {
                Some(image) => state.image.replace(image),
                None => None,
            }
        });
        if let Some(previous) = previous {
            let _ = window.drop_image(previous);
        }
    }
    if window.is_window_active() {
        window.request_animation_frame();
    }
    state.read(cx).image.clone()
}

impl RenderOnce for ProfileMedia {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let source = if is_profile_image_video_url(&self.url) {
            match current_video_frame(self.id, &self.url, window, cx) {
                Some(frame) => ImageSource::Render(frame),
                None => {
                    let mut placeholder = div();
                    placeholder.style().refine(&self.style);
                    return placeholder.into_any_element();
                }
            }
        } else {
            ImageSource::from(self.url.to_string())
        };
        let mut media = img(source).object_fit(self.object_fit);
        media.style().refine(&self.style);
        media.into_any_element()
    }
}
