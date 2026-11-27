use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_i18n::t;

use super::{BlockContext, BlockFrame, block_surface, element_key, profile_markdown};

const PAPER_ELEVATION: i8 = 1;
const EMPTY_OPACITY: f32 = 0.5;

pub fn text_block(
    content: &str,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let body = if content.is_empty() {
        div()
            .opacity(EMPTY_OPACITY)
            .text_size(frame.scale.font_md())
            .child(t("settings:profile.blocks.text"))
            .into_any_element()
    } else {
        div()
            .text_size(frame.scale.font_md())
            .child(profile_markdown(
                content,
                &element_key(context, "text"),
                frame.scale.font_md(),
                frame.text_effect,
                context,
                window,
                cx,
            ))
            .into_any_element()
    };
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .p(frame.padding_or(1.5))
        .child(frame.align(div().relative().flex().flex_col().size_full().child(body)))
        .into_any_element()
}
