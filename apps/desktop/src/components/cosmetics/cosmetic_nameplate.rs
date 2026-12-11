use gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::cosmetics::raster::{
    BoxKind, BoxRaster, LayerSegment, layer_segments, render_box, render_nameplate_fade,
};
use mutualzz_protocol::{CosmeticKind, CosmeticLayer, CosmeticSpec, EquippedCosmetics};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::ThemeKind;

use super::cosmetic_layers::{cosmetic_canvas, css_rgba, left_anchored_image, signature};
use super::cosmetic_motion::cosmetic_motion_allowed;
use crate::stores::cosmetic_store;

const HOVER_TINT: f32 = 0.08;
const ACTIVE_TINT: f32 = 0.14;

#[derive(IntoElement)]
pub struct CosmeticNameplate {
    pub user_cosmetics: Option<EquippedCosmetics>,
    pub member_cosmetics: Option<EquippedCosmetics>,
    pub spec_override: Option<Option<CosmeticSpec>>,
    pub hovered: bool,
    pub active: bool,
    pub radius: f32,
    pub rest: RestClient,
}

impl RenderOnce for CosmeticNameplate {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spec = match self.spec_override {
            Some(spec) => spec,
            None => cosmetic_store::equipped_spec(
                CosmeticKind::Nameplate,
                self.user_cosmetics.as_ref(),
                self.member_cosmetics.as_ref(),
                &self.rest,
                cx,
            ),
        };
        let Some(spec) = spec.filter(|spec| !spec.layers.is_empty()) else {
            return div().into_any_element();
        };
        let animate = self.hovered && cosmetic_motion_allowed();
        let radius = self.radius;
        let dark = cx.theme().kind == ThemeKind::Dark;
        let primary = cx.theme().typography.colors.primary;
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
                        format!("cosmetic-nameplate-{canvas_signature}-{animate}"),
                        canvas_signature,
                        animate,
                        move |context, cache, _window, _cx| {
                            render_box(
                                BoxRaster {
                                    spec: &spec,
                                    layers: layers.clone(),
                                    kind: BoxKind::Nameplate,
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
                    left_anchored_image(
                        self.rest.cosmetic_asset_url(&layer.asset_id, animate),
                        radius,
                        animate,
                        window,
                        cx,
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .into_any_element()
                }
            };
            container = container.child(child);
        }
        let fade_signature = signature(("nameplate-fade", dark, radius.to_bits()));
        container
            .child(
                cosmetic_canvas(
                    format!("cosmetic-nameplate-fade-{fade_signature}"),
                    fade_signature,
                    false,
                    move |context, _cache, _window, _cx| {
                        render_nameplate_fade(
                            context.width,
                            context.height,
                            context.scale,
                            radius,
                            dark,
                        )
                    },
                    window,
                    cx,
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when(self.active || self.hovered, |container| {
                let tint = if self.active { ACTIVE_TINT } else { HOVER_TINT };
                container.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(px(radius))
                        .bg(primary.opacity(tint)),
                )
            })
            .into_any_element()
    }
}
