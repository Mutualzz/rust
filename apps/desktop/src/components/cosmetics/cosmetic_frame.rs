use std::sync::Arc;

use gpui::{AnyElement, App, IntoElement, RenderImage, RenderOnce, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::cosmetics::raster::{
    FrameImage, FramePass, FrameRaster, SourceImage, frame_reach, render_frame,
};
use mutualzz_protocol::{COSMETIC_FRAME_UNIT, CosmeticLayer, CosmeticSpec};

use super::cosmetic_layers::{cosmetic_canvas, css_rgba, frame_index, signature};
use super::cosmetic_motion::use_cosmetic_animate;

pub fn frame_card_radius(spec: Option<&CosmeticSpec>, unit: f32, fallback: f32) -> f32 {
    match spec.filter(|spec| !spec.layers.is_empty()) {
        Some(spec) => spec.frame_card_radius() * (unit / COSMETIC_FRAME_UNIT),
        None => fallback,
    }
}

struct LoadedImage {
    asset_id: String,
    image: Arc<RenderImage>,
}

fn load_images(
    spec: &CosmeticSpec,
    rest: &RestClient,
    animate: bool,
    window: &mut Window,
    cx: &mut App,
) -> Vec<LoadedImage> {
    spec.layers
        .iter()
        .filter_map(|layer| match layer {
            CosmeticLayer::Image(image) => Some(image.asset_id.clone()),
            _ => None,
        })
        .filter_map(|asset_id| {
            let url = rest.cosmetic_asset_url(&asset_id, animate);
            let resource = gpui::Resource::Uri(gpui::SharedUri::from(url));
            let image = window
                .use_asset::<gpui::ImgResourceLoader>(&resource, cx)?
                .ok()?;
            Some(LoadedImage { asset_id, image })
        })
        .collect()
}

struct FrameCanvas<'spec> {
    spec: &'spec CosmeticSpec,
    pass: FramePass,
    unit: f32,
    reach: f32,
    images: Arc<Vec<LoadedImage>>,
    animate: bool,
}

fn frame_canvas(canvas: FrameCanvas, window: &mut Window, cx: &mut App) -> AnyElement {
    let FrameCanvas {
        spec,
        pass,
        unit,
        reach,
        images,
        animate,
    } = canvas;
    let spec_key = signature(serde_json::to_string(spec).unwrap_or_default());
    let loaded: Vec<&str> = images.iter().map(|image| image.asset_id.as_str()).collect();
    let canvas_signature = signature((spec_key, pass == FramePass::Glow, unit.to_bits(), loaded));
    let spec = spec.clone();
    cosmetic_canvas(
        format!("cosmetic-frame-{canvas_signature}-{animate}"),
        canvas_signature,
        animate,
        move |context, cache, _window, _cx| {
            let mut sources_animate = false;
            let frame_images: Vec<FrameImage> = images
                .iter()
                .filter_map(|loaded| {
                    let index = if context.frame.animate && loaded.image.frame_count() > 1 {
                        sources_animate = true;
                        frame_index(&loaded.image, context.frame.time_ms)
                    } else {
                        0
                    };
                    let pixel_size = loaded.image.size(index);
                    Some(FrameImage {
                        asset_id: &loaded.asset_id,
                        source: SourceImage {
                            width: pixel_size.width.0 as u32,
                            height: pixel_size.height.0 as u32,
                            bgra: loaded.image.as_bytes(index)?,
                        },
                        source_key: signature((loaded.image.id, index)),
                    })
                })
                .collect();
            let mut raster = render_frame(
                FrameRaster {
                    spec: &spec,
                    card_width: (context.width - reach * 2.0).max(0.0),
                    card_height: (context.height - reach * 2.0).max(0.0),
                    unit,
                    scale: context.scale,
                    pass,
                },
                context.frame,
                &css_rgba,
                &frame_images,
                cache,
            )?;
            raster.animating |= sources_animate && pass == FramePass::Front;
            Some(raster)
        },
        window,
        cx,
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[derive(IntoElement)]
pub struct CosmeticProfileFrame {
    pub spec: Option<CosmeticSpec>,
    pub unit: f32,
    pub rest: RestClient,
    pub child: AnyElement,
}

impl RenderOnce for CosmeticProfileFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(spec) = self.spec.filter(|spec| !spec.layers.is_empty()) else {
            return self.child;
        };
        let unit = self.unit;
        let animate = use_cosmetic_animate();
        let reach = frame_reach(&spec, unit);
        let images = Arc::new(load_images(&spec, &self.rest, animate, window, cx));
        let glow = frame_canvas(
            FrameCanvas {
                spec: &spec,
                pass: FramePass::Glow,
                unit,
                reach,
                images: images.clone(),
                animate,
            },
            window,
            cx,
        );
        let front = frame_canvas(
            FrameCanvas {
                spec: &spec,
                pass: FramePass::Front,
                unit,
                reach,
                images,
                animate,
            },
            window,
            cx,
        );
        div()
            .relative()
            .flex()
            .flex_none()
            .p(px(reach))
            .child(glow)
            .child(self.child)
            .child(front)
            .into_any_element()
    }
}
