use gpui::{AnyElement, App, IntoElement, ObjectFit, RenderOnce, Window, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::cosmetics::raster::{
    Corner, DecorationPass, DecorationRaster, LayerSegment, decoration_glow_padding,
    decoration_has_pass, decoration_padding, layer_segments, render_decoration,
    shows_decoration_art,
};
use mutualzz_protocol::{
    COSMETIC_DECORATION_AVATAR_AREA, CosmeticKind, CosmeticLayer, CosmeticSpec, EquippedCosmetics,
    User, resolve_equipped_cosmetic_id,
};

use super::cosmetic_layers::{cosmetic_canvas, css_rgba, signature};
use super::cosmetic_motion::{cosmetic_hover_scope, use_cosmetic_animate};
use crate::components::profile::blocks::image_pixel_size;
use crate::stores::cosmetic_store;

#[derive(Clone, Default)]
pub struct AvatarCosmeticOverrides {
    pub decoration: Option<Option<CosmeticSpec>>,
}

pub fn has_decoration(
    user: Option<&User>,
    member_cosmetics: Option<&EquippedCosmetics>,
    overrides: &AvatarCosmeticOverrides,
) -> bool {
    match &overrides.decoration {
        Some(spec) => spec.is_some(),
        None => user.is_some_and(|user| {
            resolve_equipped_cosmetic_id(
                CosmeticKind::Decoration,
                user.equipped_cosmetics.as_ref(),
                member_cosmetics,
            )
            .is_some()
        }),
    }
}

fn spec_signature(spec: &CosmeticSpec) -> u64 {
    signature(serde_json::to_string(spec).unwrap_or_default())
}

#[derive(IntoElement)]
pub struct DecoratedAvatar {
    pub avatar: AnyElement,
    pub user_id: String,
    pub user_cosmetics: Option<EquippedCosmetics>,
    pub member_cosmetics: Option<EquippedCosmetics>,
    pub overrides: AvatarCosmeticOverrides,
    pub size: f32,
    pub rest: RestClient,
}

impl RenderOnce for DecoratedAvatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spec = match self.overrides.decoration {
            Some(spec) => spec,
            None => cosmetic_store::equipped_spec(
                CosmeticKind::Decoration,
                self.user_cosmetics.as_ref(),
                self.member_cosmetics.as_ref(),
                &self.rest,
                cx,
            ),
        };
        let size = self.size;
        let rest = self.rest;
        let stack = div().relative().flex_none().size(px(size));
        let content = match spec.filter(|spec| !spec.layers.is_empty()) {
            None => stack.child(self.avatar),
            Some(spec) => stack
                .child(DecorationLayers {
                    spec: spec.clone(),
                    size,
                    pass: DecorationPass::Glow,
                    rest: rest.clone(),
                })
                .child(self.avatar)
                .child(DecorationLayers {
                    spec,
                    size,
                    pass: DecorationPass::Rings,
                    rest,
                }),
        };
        cosmetic_hover_scope(
            format!("cosmetic-avatar-{}", self.user_id),
            content,
            window,
            cx,
        )
    }
}

#[derive(IntoElement)]
struct DecorationLayers {
    spec: CosmeticSpec,
    size: f32,
    pass: DecorationPass,
    rest: RestClient,
}

impl RenderOnce for DecorationLayers {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let has_images = self.pass == DecorationPass::Rings
            && self
                .spec
                .layers
                .iter()
                .any(|layer| matches!(layer, CosmeticLayer::Image(_)));
        if !decoration_has_pass(&self.spec, self.pass) && !has_images {
            return div().into_any_element();
        }
        let animate = use_cosmetic_animate();
        let size = self.size;
        let padding = match self.pass {
            DecorationPass::Glow => decoration_glow_padding(&self.spec, size),
            DecorationPass::Rings => decoration_padding(&self.spec, size),
        };
        let spec_key = spec_signature(&self.spec);
        let segments = match self.pass {
            DecorationPass::Glow => vec![LayerSegment::Drawn(0..self.spec.layers.len())],
            DecorationPass::Rings => layer_segments(&self.spec),
        };
        let mut container = div()
            .absolute()
            .top(px(-padding))
            .left(px(-padding))
            .size(px(size + padding * 2.0));
        for segment in segments {
            let child = match segment {
                LayerSegment::Drawn(layers) => {
                    let canvas_signature = signature((
                        spec_key,
                        size.to_bits(),
                        self.pass == DecorationPass::Glow,
                        layers.start,
                        layers.end,
                    ));
                    let spec = self.spec.clone();
                    let pass = self.pass;
                    cosmetic_canvas(
                        format!("cosmetic-decoration-{canvas_signature}-{animate}"),
                        canvas_signature,
                        animate,
                        move |context, cache, _window, _cx| {
                            render_decoration(
                                DecorationRaster {
                                    spec: &spec,
                                    layers: layers.clone(),
                                    size,
                                    corner: Corner::Circle,
                                    scale: context.scale,
                                    pass,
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
                    let Some(CosmeticLayer::Image(layer)) = self.spec.layers.get(index) else {
                        continue;
                    };
                    let url = self.rest.cosmetic_asset_url(&layer.asset_id, animate);
                    let Some((natural_width, _)) = image_pixel_size(&url, window, cx) else {
                        continue;
                    };
                    let scale = natural_width / COSMETIC_DECORATION_AVATAR_AREA;
                    if scale > 1.0 && !shows_decoration_art(size) {
                        continue;
                    }
                    let drawn_size = size * scale;
                    let offset = padding - (drawn_size - size) / 2.0;
                    img(url)
                        .absolute()
                        .top(px(offset))
                        .left(px(offset))
                        .size(px(drawn_size))
                        .object_fit(ObjectFit::Fill)
                        .into_any_element()
                }
            };
            container = container.child(child);
        }
        container.into_any_element()
    }
}
