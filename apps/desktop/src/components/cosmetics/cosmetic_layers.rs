use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Canvas, Corners, Entity, Pixels, RenderImage, SharedString, Window, px, size,
};
use mutualzz_client::cosmetics::raster::{FrameTime, RasterCache, RasterImage, Rgba};
use mutualzz_ui_core::parse_css_color;

static EPOCH: OnceLock<Instant> = OnceLock::new();

pub fn css_rgba(value: &str) -> Option<Rgba> {
    let rgb = parse_css_color(value)?.to_rgb();
    Some([rgb.r, rgb.g, rgb.b, rgb.a])
}

pub fn frame_time(animate: bool) -> FrameTime {
    let epoch = *EPOCH.get_or_init(Instant::now);
    FrameTime {
        time_ms: epoch.elapsed().as_secs_f64() * 1000.0,
        animate,
    }
}

pub fn signature(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

#[derive(Default)]
pub struct CanvasState {
    pub cache: RasterCache,
    image: Option<Arc<RenderImage>>,
    signature: u64,
    animating: bool,
}

pub struct RasterContext {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub frame: FrameTime,
}

fn to_render_image(raster: RasterImage) -> Option<RenderImage> {
    let buffer = image::RgbaImage::from_raw(raster.width, raster.height, raster.bgra)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

fn current_image(
    state: &Entity<CanvasState>,
    signature: u64,
    animate: bool,
    bounds: Bounds<Pixels>,
    draw: &dyn Fn(&RasterContext, &mut RasterCache, &mut Window, &mut App) -> Option<RasterImage>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let scale = window.scale_factor();
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let full_signature = self::signature((
        signature,
        width.to_bits(),
        height.to_bits(),
        scale.to_bits(),
        animate,
    ));
    {
        let current = state.read(cx);
        if current.signature == full_signature
            && !current.animating
            && let Some(image) = &current.image
        {
            return Some(image.clone());
        }
    }
    let context = RasterContext {
        width,
        height,
        scale,
        frame: frame_time(animate),
    };
    let mut cache = state.update(cx, |state, _cx| std::mem::take(&mut state.cache));
    let raster = draw(&context, &mut cache, window, cx);
    let animating = raster.as_ref().is_some_and(|raster| raster.animating);
    let image = raster.and_then(to_render_image).map(Arc::new);
    let previous = state.update(cx, |state, _cx| {
        state.cache = cache;
        state.signature = full_signature;
        state.animating = animating;
        std::mem::replace(&mut state.image, image.clone())
    });
    if let Some(previous) = previous {
        let _ = window.drop_image(previous);
    }
    if animating {
        window.request_animation_frame();
    }
    image
}

pub fn cosmetic_canvas(
    key: impl Into<SharedString>,
    signature: u64,
    animate: bool,
    draw: impl Fn(&RasterContext, &mut RasterCache, &mut Window, &mut App) -> Option<RasterImage>
    + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Canvas<Option<Arc<RenderImage>>> {
    let state = window.use_keyed_state(key.into(), cx, |_window, _cx| CanvasState::default());
    gpui::canvas(
        move |bounds, window, cx| {
            current_image(&state, signature, animate, bounds, &draw, window, cx)
        },
        |bounds, image, window, _cx| {
            let Some(image) = image else {
                return;
            };
            let scale = window.scale_factor();
            let pixel_size = image.size(0);
            let image_bounds = Bounds::new(
                bounds.origin,
                size(
                    px(pixel_size.width.0 as f32 / scale),
                    px(pixel_size.height.0 as f32 / scale),
                ),
            );
            let _ = window.paint_image(
                image_bounds,
                image_bounds,
                Corners::default(),
                image,
                0,
                false,
            );
        },
    )
}

pub fn frame_index(image: &RenderImage, time_ms: f64) -> usize {
    let delays: Vec<Duration> = (0..image.frame_count())
        .map(|index| Duration::from(image.delay(index)))
        .collect();
    let total: f64 = delays
        .iter()
        .map(|delay| delay.as_secs_f64() * 1000.0)
        .sum();
    if total <= 0.0 {
        return 0;
    }
    let mut remaining = time_ms.rem_euclid(total);
    for (index, delay) in delays.iter().enumerate() {
        let delay_ms = delay.as_secs_f64() * 1000.0;
        if remaining < delay_ms {
            return index;
        }
        remaining -= delay_ms;
    }
    0
}

pub fn left_anchored_image(
    url: String,
    radius: f32,
    animate: bool,
    window: &mut Window,
    cx: &mut App,
) -> Canvas<Option<(Arc<RenderImage>, usize)>> {
    let resource = gpui::Resource::Uri(gpui::SharedUri::from(url));
    let image = window
        .use_asset::<gpui::ImgResourceLoader>(&resource, cx)
        .and_then(Result::ok);
    gpui::canvas(
        move |_bounds, window, _cx| {
            let image = image?;
            let index = if animate && image.frame_count() > 1 {
                window.request_animation_frame();
                frame_index(&image, frame_time(true).time_ms)
            } else {
                0
            };
            Some((image, index))
        },
        move |bounds, image, window, _cx| {
            let Some((image, index)) = image else {
                return;
            };
            let natural = image.size(index);
            let natural_width = natural.width.0 as f32;
            let natural_height = natural.height.0 as f32;
            if natural_width <= 0.0 || natural_height <= 0.0 {
                return;
            }
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let cover = (width / natural_width).max(height / natural_height);
            let drawn_height = natural_height * cover;
            let image_bounds = Bounds::new(
                gpui::point(
                    bounds.origin.x,
                    bounds.origin.y + px((height - drawn_height) / 2.0),
                ),
                size(px(natural_width * cover), px(drawn_height)),
            );
            let _ = window.paint_image(
                bounds,
                image_bounds,
                Corners::all(px(radius)),
                image,
                index,
                false,
            );
        },
    )
}
