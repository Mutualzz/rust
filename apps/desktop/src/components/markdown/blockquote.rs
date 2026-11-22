use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_ui::ActiveTheme;

const BORDER_WIDTH: f32 = 4.0;
const PADDING_LEFT_EM: f32 = 0.5;

pub fn blockquote(children: Vec<AnyElement>, font_size: f32, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    div()
        .flex()
        .flex_col()
        .w_full()
        .border_l(px(BORDER_WIDTH))
        .border_color(text_colors.muted)
        .pl(px(font_size * PADDING_LEFT_EM))
        .text_color(text_colors.primary)
        .children(children)
        .into_any_element()
}
