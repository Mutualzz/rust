use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Corners, Entity, Hsla, RenderImage, SharedString, Task, Window, point,
    prelude::*, px, size,
};
use mutualzz_client::profile::rotate::{
    RotatedBlock, RotatedBlockInput, RotatedBlockRenderer, RotatedBorder, RotatedShadow,
};

use super::BlockFrame;

pub struct RotatedLayer {
    pub url: Option<String>,
    pub cover: bool,
    pub crop: mutualzz_client::profile::image::ProfileImageCrop,
    pub background: Option<Hsla>,
    pub degrees: f32,
}

struct RenderedRotation {
    signature: u64,
    image: Arc<RenderImage>,
    logical_size: (f32, f32),
    started_at: Instant,
}

#[derive(Default)]
struct RotationCache {
    rendered: Option<RenderedRotation>,
    animation_task: Option<Task<()>>,
}

fn rgba(color: Hsla) -> [u8; 4] {
    let rgb = color.to_rgb();
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(rgb.r), byte(rgb.g), byte(rgb.b), byte(rgb.a)]
}

fn frame_bytes(source: &RenderImage, frame_index: usize) -> Option<(&[u8], u32, u32)> {
    let pixel_size = source.size(frame_index);
    source
        .as_bytes(frame_index)
        .map(|bytes| (bytes, pixel_size.width.0 as u32, pixel_size.height.0 as u32))
}

fn image_frame(rotated: RotatedBlock, delay: image::Delay) -> Option<image::Frame> {
    let buffer = image::RgbaImage::from_raw(rotated.width, rotated.height, rotated.bgra)?;
    Some(image::Frame::from_parts(buffer, 0, 0, delay))
}

fn render_all_frames(renderer: &RotatedBlockRenderer, source: &RenderImage) -> Option<RenderImage> {
    let frames = (0..source.frame_count())
        .map(|frame_index| {
            let rotated = renderer.render(frame_bytes(source, frame_index))?;
            image_frame(rotated, source.delay(frame_index))
        })
        .collect::<Option<Vec<image::Frame>>>()?;
    Some(RenderImage::new(frames))
}

pub(super) fn current_frame(image: &RenderImage, elapsed: Duration) -> usize {
    let delays: Vec<Duration> = (0..image.frame_count())
        .map(|frame_index| Duration::from(image.delay(frame_index)))
        .collect();
    let total: Duration = delays.iter().sum();
    if total.is_zero() {
        return 0;
    }
    let mut remaining = Duration::from_nanos((elapsed.as_nanos() % total.as_nanos()) as u64);
    for (frame_index, delay) in delays.iter().enumerate() {
        if remaining < *delay {
            return frame_index;
        }
        remaining -= *delay;
    }
    0
}

fn replace_rendered(
    cache: &Entity<RotationCache>,
    rendered: RenderedRotation,
    window: &mut Window,
    cx: &mut App,
) {
    let previous = cache.update(cx, |cache, _cx| cache.rendered.replace(rendered));
    if let Some(previous) = previous {
        let _ = window.drop_image(previous.image);
    }
}

fn animate_frames(
    cache: &Entity<RotationCache>,
    renderer: Arc<RotatedBlockRenderer>,
    source: Arc<RenderImage>,
    signature: u64,
    logical_size: (f32, f32),
    window: &mut Window,
    cx: &mut App,
) {
    let task_cache = cache.clone();
    let task = window.spawn(cx, async move |cx| {
        let animated = cx
            .background_executor()
            .spawn(async move { render_all_frames(&renderer, &source) })
            .await;
        let Some(animated) = animated else {
            return;
        };
        let _ = cx.update(|window, cx| {
            let still_current = task_cache
                .read(cx)
                .rendered
                .as_ref()
                .is_some_and(|rendered| rendered.signature == signature);
            if !still_current {
                return;
            }
            replace_rendered(
                &task_cache,
                RenderedRotation {
                    signature,
                    image: Arc::new(animated),
                    logical_size,
                    started_at: Instant::now(),
                },
                window,
                cx,
            );
            window.refresh();
        });
    });
    cache.update(cx, |cache, _cx| cache.animation_task = Some(task));
}

fn cached_rotation(
    cache: &Entity<RotationCache>,
    layer: &RotatedLayer,
    frame: &BlockFrame,
    bounds: Bounds<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Option<(Arc<RenderImage>, (f32, f32), Instant)> {
    let scale = window.scale_factor();
    let box_width = (f32::from(bounds.size.width) * scale).round();
    let box_height = (f32::from(bounds.size.height) * scale).round();
    let source = match &layer.url {
        Some(url) => {
            let resource = gpui::Resource::Uri(gpui::SharedUri::from(url.clone()));
            Some(
                window
                    .use_asset::<gpui::ImgResourceLoader>(&resource, cx)?
                    .ok()?,
            )
        }
        None => None,
    };
    let border = frame.border.map(|(width, color, dashed)| RotatedBorder {
        width: width * scale,
        rgba: rgba(color),
        dashed,
    });
    let shadow = frame.shadow.map(|shadow| RotatedShadow {
        offset_y: f32::from(shadow.offset_y) * scale,
        blur: f32::from(shadow.blur) * scale,
        spread: f32::from(shadow.spread) * scale,
        rgba: rgba(shadow.color),
    });
    let input = RotatedBlockInput {
        box_width,
        box_height,
        cover: layer.cover,
        crop: layer.crop,
        background: layer.background.map(rgba),
        radius: f32::from(frame.radius()) * scale,
        border,
        shadow,
        degrees: layer.degrees,
    };
    let mut hasher = DefaultHasher::new();
    (
        layer.url.as_deref(),
        input.cover,
        (
            input.crop.focus_x.to_bits(),
            input.crop.focus_y.to_bits(),
            input.crop.zoom.to_bits(),
        ),
        input.background,
        input.degrees.to_bits(),
        box_width.to_bits(),
        box_height.to_bits(),
        input.radius.to_bits(),
        border.map(|border| (border.width.to_bits(), border.rgba, border.dashed)),
        shadow.map(|shadow| {
            (
                shadow.offset_y.to_bits(),
                shadow.blur.to_bits(),
                shadow.spread.to_bits(),
                shadow.rgba,
            )
        }),
    )
        .hash(&mut hasher);
    let signature = hasher.finish();
    if let Some(rendered) = &cache.read(cx).rendered
        && rendered.signature == signature
    {
        return Some((
            rendered.image.clone(),
            rendered.logical_size,
            rendered.started_at,
        ));
    }
    let renderer = Arc::new(RotatedBlockRenderer::new(input)?);
    let first = renderer.render(source.as_ref().and_then(|source| frame_bytes(source, 0)))?;
    let (pixel_width, pixel_height) = renderer.size();
    let logical_size = (pixel_width as f32 / scale, pixel_height as f32 / scale);
    let delay = source
        .as_ref()
        .map_or(image::Delay::from_numer_denom_ms(0, 1), |source| {
            source.delay(0)
        });
    let image = Arc::new(RenderImage::new(vec![image_frame(first, delay)?]));
    let started_at = Instant::now();
    replace_rendered(
        cache,
        RenderedRotation {
            signature,
            image: image.clone(),
            logical_size,
            started_at,
        },
        window,
        cx,
    );
    cache.update(cx, |cache, _cx| cache.animation_task = None);
    if let Some(source) = source.filter(|source| source.frame_count() > 1) {
        animate_frames(cache, renderer, source, signature, logical_size, window, cx);
    }
    Some((image, logical_size, started_at))
}

pub fn rotated_layer(
    key: SharedString,
    layer: RotatedLayer,
    frame: &BlockFrame,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let cache = window.use_keyed_state(key, cx, |_window, _cx| RotationCache::default());
    let frame = *frame;
    gpui::canvas(
        move |bounds, window, cx| {
            let (image, logical_size, started_at) =
                cached_rotation(&cache, &layer, &frame, bounds, window, cx)?;
            let animated =
                image.frame_count() > 1 && window.is_window_active() && !cx.reduce_motion();
            let frame_index = if animated {
                window.request_animation_frame();
                current_frame(&image, started_at.elapsed())
            } else {
                0
            };
            Some((bounds, image, logical_size, frame_index))
        },
        |_bounds, rendered, window, _cx| {
            let Some((bounds, image, (width, height), frame_index)) = rendered else {
                return;
            };
            let center = bounds.center();
            let image_bounds = Bounds::new(
                point(center.x - px(width / 2.0), center.y - px(height / 2.0)),
                size(px(width), px(height)),
            );
            let _ = window.paint_image(
                image_bounds,
                image_bounds,
                Corners::default(),
                image,
                frame_index,
                false,
            );
        },
    )
    .size_full()
    .into_any_element()
}
