use std::sync::Arc;

use gpui::{AnyElement, App, RenderImage, div, img, prelude::*, px};
use mutualzz_client::bridges::{
    ITEM_ICON_SIZE, SlotIconPixels, block_cube_bounds, item_name, load_slot_icon,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_ui::StyledTypography;
use mutualzz_ui_core::TypographyLevel;

use crate::stores::query_client;

const MISSING_FONT_SIZE: f32 = 10.0;
const MISSING_LINE_HEIGHT: f32 = 1.1;

pub enum SlotIconImage {
    Block {
        image: Arc<RenderImage>,
        width: f32,
        height: f32,
    },
    Item(Arc<RenderImage>),
    Missing,
}

fn to_render_image(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

fn slot_icon_key(item_type: &str) -> QueryKey {
    QueryKey::new(["minecraft-slot-icon", item_type])
}

pub fn slot_icon(item_type: &str, cx: &mut App) -> AnyElement {
    let key = slot_icon_key(item_type);
    let fetch_type = item_type.to_owned();
    query_client::ensure_finished(
        &key,
        QueryOptions::once(),
        move || {
            let item_type = fetch_type.clone();
            async move { Ok(load_slot_icon(&item_type).await) }
        },
        |pixels: SlotIconPixels, _cx| match pixels {
            SlotIconPixels::Block(pixels) => {
                let (min, max) = block_cube_bounds();
                SlotIconImage::Block {
                    image: to_render_image(pixels),
                    width: max[0] - min[0],
                    height: max[1] - min[1],
                }
            }
            SlotIconPixels::Item(pixels) => SlotIconImage::Item(to_render_image(pixels)),
            SlotIconPixels::Missing => SlotIconImage::Missing,
        },
        cx,
    );
    match query_client::data::<SlotIconImage>(&key, cx) {
        None => div().into_any_element(),
        Some(SlotIconImage::Block {
            image,
            width,
            height,
        }) => img(image.clone())
            .w(px(*width))
            .h(px(*height))
            .into_any_element(),
        Some(SlotIconImage::Item(image)) => img(image.clone())
            .size(px(ITEM_ICON_SIZE))
            .into_any_element(),
        Some(SlotIconImage::Missing) => div()
            .typography(TypographyLevel::BodyXs)
            .text_size(px(MISSING_FONT_SIZE))
            .line_height(gpui::relative(MISSING_LINE_HEIGHT))
            .text_center()
            .line_clamp(2)
            .child(item_name(item_type))
            .into_any_element(),
    }
}
