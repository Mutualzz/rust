use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Corners, ElementId, ImageSource, ObjectFit, Pixels, Refineable, RenderImage,
    SharedString, StyleRefinement, Window, canvas, div, img, point, prelude::*, px, size,
};
use mutualzz_client::profile::image::{
    ProfileImageCrop, is_profile_image_video_url, profile_image_media_rect,
};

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
    crop: Option<(ProfileImageCrop, Pixels)>,
    style: StyleRefinement,
}

impl ProfileMedia {
    pub fn new(id: impl Into<ElementId>, url: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            url: url.into(),
            object_fit: ObjectFit::Cover,
            crop: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn crop(mut self, crop: ProfileImageCrop, radius: Pixels) -> Self {
        self.crop = (!crop.is_default()).then_some((crop, radius));
        self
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

fn loaded_image(url: &SharedString, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
    let resource = gpui::Resource::Uri(gpui::SharedUri::from(url.to_string()));
    window
        .use_asset::<gpui::ImgResourceLoader>(&resource, cx)?
        .ok()
}

pub fn profile_media_image(
    id: impl Into<ElementId>,
    url: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    if is_profile_image_video_url(url) {
        current_video_frame(id.into(), url, window, cx)
    } else {
        loaded_image(url, window, cx)
    }
}

fn cropped_media(
    media: ProfileMedia,
    crop: ProfileImageCrop,
    radius: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let image = profile_media_image(media.id.clone(), &media.url, window, cx);
    let started_at = *window
        .use_keyed_state((media.id.clone(), "crop-started"), cx, |_window, _cx| {
            Instant::now()
        })
        .read(cx);
    let mut container = div();
    container.style().refine(&media.style);
    let Some(image) = image else {
        return container.into_any_element();
    };
    let animated = image.frame_count() > 1 && window.is_window_active() && !cx.reduce_motion();
    container
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds: Bounds<Pixels>, _state, window, _cx| {
                    let frame_index = if animated {
                        window.request_animation_frame();
                        super::rotated_layer::current_frame(&image, started_at.elapsed())
                    } else {
                        0
                    };
                    let natural = image.size(frame_index);
                    let rect = profile_image_media_rect(
                        (f32::from(bounds.size.width), f32::from(bounds.size.height)),
                        (natural.width.0 as f32, natural.height.0 as f32),
                        true,
                        crop,
                    );
                    let image_bounds = Bounds::new(
                        point(
                            bounds.origin.x + px(rect.left),
                            bounds.origin.y + px(rect.top),
                        ),
                        size(px(rect.width), px(rect.height)),
                    );
                    let _ = window.paint_image(
                        bounds,
                        image_bounds,
                        Corners::all(radius),
                        image.clone(),
                        frame_index,
                        false,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for ProfileMedia {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some((crop, radius)) = self
            .crop
            .filter(|_| matches!(self.object_fit, ObjectFit::Cover))
        {
            return cropped_media(self, crop, radius, window, cx);
        }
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
