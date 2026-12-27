use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use gpui::{AnyElement, App, Corners, Entity, RenderImage, Window, canvas, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::profile::draw::render_svg_contain_bgra;
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::parse_css_color;

use super::{BlockContext, BlockFrame, element_key};
use crate::components::paper::{self, paper};

const PAPER_ELEVATION: i8 = 1;
const PAPER_ELEVATION_EMBOSSED: i8 = 5;
const EMPTY_ICON_SIZE: f32 = 32.0;
const EMPTY_ICON_OPACITY: f32 = 0.3;

struct RenderedDrawing {
    svg_hash: u64,
    width: u32,
    height: u32,
    image: Arc<RenderImage>,
}

#[derive(Default)]
struct DrawRenderState {
    rendered: Option<RenderedDrawing>,
}

fn svg_hash(svg: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    svg.hash(&mut hasher);
    hasher.finish()
}

fn rendered_image(
    state: &Entity<DrawRenderState>,
    svg: &str,
    width: u32,
    height: u32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let hash = svg_hash(svg);
    if let Some(rendered) = &state.read(cx).rendered
        && rendered.svg_hash == hash
        && rendered.width == width
        && rendered.height == height
    {
        return Some(rendered.image.clone());
    }
    let pixels = render_svg_contain_bgra(svg, width, height).ok()?;
    let buffer = image::RgbaImage::from_raw(width, height, pixels)?;
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
    let previous = state.update(cx, |state, _cx| {
        state.rendered.replace(RenderedDrawing {
            svg_hash: hash,
            width,
            height,
            image: image.clone(),
        })
    });
    if let Some(previous) = previous {
        let _ = window.drop_image(previous.image);
    }
    Some(image)
}

#[derive(IntoElement)]
pub struct SvgContain {
    pub id: gpui::ElementId,
    pub svg: String,
    pub radius: gpui::Pixels,
}

impl RenderOnce for SvgContain {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id, cx, |_window, _cx| DrawRenderState::default());
        let svg = self.svg;
        let radius = self.radius;
        canvas(
            move |bounds, window, cx| {
                let scale = window.scale_factor();
                let width = (f32::from(bounds.size.width) * scale).round().max(1.0) as u32;
                let height = (f32::from(bounds.size.height) * scale).round().max(1.0) as u32;
                rendered_image(&state, &svg, width, height, window, cx)
            },
            move |bounds, image, window, _cx| {
                if let Some(image) = image {
                    let _ =
                        window.paint_image(bounds, bounds, Corners::all(radius), image, 0, false);
                }
            },
        )
        .size_full()
    }
}

pub fn draw_block(
    svg_data: Option<&str>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &mut App,
) -> AnyElement {
    let radius = frame.radius();
    let Some(svg) = svg_data.filter(|svg| !svg.is_empty()) else {
        return super::without_outline(
            paper(
                PaperProps {
                    elevation: paper::embossed(PAPER_ELEVATION_EMBOSSED, PAPER_ELEVATION),
                    ..paper::default_props()
                },
                cx,
            ),
            frame,
        )
        .size_full()
        .rounded(radius)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .opacity(EMPTY_ICON_OPACITY)
                .child(Icon::new(IconName::PencilSimple).size(frame.scale.px(EMPTY_ICON_SIZE))),
        )
        .into_any_element();
    };
    let background = background_color
        .and_then(parse_css_color)
        .unwrap_or_else(gpui::transparent_black);
    super::without_outline(
        paper(
            PaperProps {
                elevation: 0,
                ..paper::default_props()
            },
            cx,
        ),
        frame,
    )
    .size_full()
    .rounded(radius)
    .overflow_hidden()
    .bg(background)
    .child(SvgContain {
        id: element_key(context, "draw-render").into(),
        svg: svg.to_owned(),
        radius,
    })
    .into_any_element()
}
