use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Corners, Entity, Hsla, RenderImage, SharedString, Window, point,
    prelude::*, px, size,
};
use mutualzz_client::profile::rotate::{RotatedBlockInput, RotatedBorder, render_rotated_block};

use super::BlockFrame;

pub struct RotatedLayer {
    pub url: Option<String>,
    pub cover: bool,
    pub background: Option<Hsla>,
    pub degrees: f32,
}

struct RenderedRotation {
    signature: u64,
    image: Arc<RenderImage>,
    logical_size: (f32, f32),
}

#[derive(Default)]
struct RotationCache {
    rendered: Option<RenderedRotation>,
}

fn rgba(color: Hsla) -> [u8; 4] {
    let rgb = color.to_rgb();
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(rgb.r), byte(rgb.g), byte(rgb.b), byte(rgb.a)]
}

fn cached_rotation(
    cache: &Entity<RotationCache>,
    layer: &RotatedLayer,
    border: Option<RotatedBorder>,
    radius: f32,
    bounds: Bounds<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Option<(Arc<RenderImage>, (f32, f32))> {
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
    let mut hasher = DefaultHasher::new();
    (
        layer.url.as_deref(),
        layer.cover,
        layer.background.map(rgba),
        layer.degrees.to_bits(),
        box_width.to_bits(),
        box_height.to_bits(),
        (radius * scale).to_bits(),
        border.map(|border| ((border.width * scale).to_bits(), border.rgba, border.dashed)),
    )
        .hash(&mut hasher);
    let signature = hasher.finish();
    if let Some(rendered) = &cache.read(cx).rendered
        && rendered.signature == signature
    {
        return Some((rendered.image.clone(), rendered.logical_size));
    }
    let image_bytes = source.as_ref().and_then(|image| {
        let pixel_size = image.size(0);
        image
            .as_bytes(0)
            .map(|bytes| (bytes, pixel_size.width.0 as u32, pixel_size.height.0 as u32))
    });
    let rotated = render_rotated_block(RotatedBlockInput {
        image_bgra: image_bytes,
        box_width,
        box_height,
        cover: layer.cover,
        background: layer.background.map(rgba),
        radius: radius * scale,
        border: border.map(|border| RotatedBorder {
            width: border.width * scale,
            ..border
        }),
        degrees: layer.degrees,
    })?;
    let logical_size = (rotated.width as f32 / scale, rotated.height as f32 / scale);
    let buffer = image::RgbaImage::from_raw(rotated.width, rotated.height, rotated.bgra)?;
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
    let previous = cache.update(cx, |cache, _cx| {
        cache.rendered.replace(RenderedRotation {
            signature,
            image: image.clone(),
            logical_size,
        })
    });
    if let Some(previous) = previous {
        let _ = window.drop_image(previous.image);
    }
    Some((image, logical_size))
}

pub fn rotated_layer(
    key: SharedString,
    layer: RotatedLayer,
    frame: &BlockFrame,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let cache = window.use_keyed_state(key, cx, |_window, _cx| RotationCache::default());
    let border = frame.border.map(|(width, color, dashed)| RotatedBorder {
        width,
        rgba: rgba(color),
        dashed,
    });
    let radius = f32::from(frame.radius());
    gpui::canvas(
        move |bounds, window, cx| {
            cached_rotation(&cache, &layer, border, radius, bounds, window, cx)
                .map(|rendered| (bounds, rendered))
        },
        |_bounds, rendered, window, _cx| {
            let Some((bounds, (image, (width, height)))) = rendered else {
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
                0,
                false,
            );
        },
    )
    .size_full()
    .into_any_element()
}
