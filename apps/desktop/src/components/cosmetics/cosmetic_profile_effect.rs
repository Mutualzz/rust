use gpui::{App, IntoElement, RenderOnce, Window, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::cosmetics::raster::{
    BoxKind, BoxRaster, LayerSegment, layer_segments, render_box,
};
use mutualzz_protocol::{CosmeticKind, CosmeticLayer, CosmeticSpec, EquippedCosmetics};

use super::cosmetic_layers::{cosmetic_canvas, css_rgba, signature};
use super::cosmetic_motion::use_cosmetic_animate;
use crate::stores::cosmetic_store;

#[derive(IntoElement)]
pub struct CosmeticProfileEffect {
    pub user_cosmetics: Option<EquippedCosmetics>,
    pub member_cosmetics: Option<EquippedCosmetics>,
    pub spec_override: Option<Option<CosmeticSpec>>,
    pub radius: f32,
    pub on_profile_page: bool,
    pub rest: RestClient,
}

impl RenderOnce for CosmeticProfileEffect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spec = match self.spec_override {
            Some(spec) => spec,
            None => cosmetic_store::equipped_spec(
                CosmeticKind::ProfileEffect,
                self.user_cosmetics.as_ref(),
                self.member_cosmetics.as_ref(),
                &self.rest,
                cx,
            ),
        };
        let Some(spec) = spec.filter(|spec| {
            !spec.layers.is_empty() && (!self.on_profile_page || spec.shows_on_profile_page())
        }) else {
            return div().into_any_element();
        };
        let animate = use_cosmetic_animate();
        let radius = self.radius;
        let spec_key = signature(serde_json::to_string(&spec).unwrap_or_default());
        let mut container = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(radius))
            .overflow_hidden();
        for segment in layer_segments(&spec) {
            let child = match segment {
                LayerSegment::Drawn(layers) => {
                    let canvas_signature =
                        signature((spec_key, radius.to_bits(), layers.start, layers.end));
                    let spec = spec.clone();
                    cosmetic_canvas(
                        format!("cosmetic-profile-effect-{canvas_signature}-{animate}"),
                        canvas_signature,
                        animate,
                        move |context, cache, _window, _cx| {
                            render_box(
                                BoxRaster {
                                    spec: &spec,
                                    layers: layers.clone(),
                                    kind: BoxKind::ProfileEffect,
                                    radius,
                                    width: context.width,
                                    height: context.height,
                                    scale: context.scale,
                                },
                                context.frame,
                                &css_rgba,
                                cache,
                            )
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
                LayerSegment::Image(index) => {
                    let Some(CosmeticLayer::Image(layer)) = spec.layers.get(index) else {
                        continue;
                    };
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .child(
                            img(self.rest.cosmetic_asset_url(&layer.asset_id, animate))
                                .w_full()
                                .rounded_t(px(radius)),
                        )
                        .into_any_element()
                }
            };
            container = container.child(child);
        }
        container.into_any_element()
    }
}
