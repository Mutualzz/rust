use gpui::{AnyElement, ObjectFit, div, img, prelude::*, px};

pub const SHEET_URL: &str = "https://proxy.mutualzz.com/assets/content/sheets/32.png";
const SHEET_COLUMNS: f32 = 62.0;

pub fn sprite_emoji(sheet_x: u16, sheet_y: u16, size: f32) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .overflow_hidden()
        .child(
            img(SHEET_URL)
                .absolute()
                .left(px(-(f32::from(sheet_x)) * size))
                .top(px(-(f32::from(sheet_y)) * size))
                .size(px(SHEET_COLUMNS * size))
                .object_fit(ObjectFit::Fill),
        )
        .into_any_element()
}
