use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::voice::{
    CALL_TILE_GAP, CallStrip, STRIP_TILE_HEIGHT, STRIP_TILE_WIDTH, TILE_ASPECT, fit_call_focus,
};

use super::call_tile::{CallTileLayout, call_tile};
use super::{CallScreen, CallStageData, CallTileData};
use crate::components::measured::measured;

fn focus_aspect(focused: &CallTileData) -> f32 {
    let Some(CallScreen::Showing(feed)) = &focused.screen else {
        return TILE_ASPECT;
    };
    match feed.dimensions() {
        Some((width, height)) if width > 0 && height > 0 => width as f32 / height as f32,
        _ => TILE_ASPECT,
    }
}

pub fn call_focus(
    data: &CallStageData,
    focused: &CallTileData,
    active: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    measured("call-focus", window, cx, |size, window, cx| {
        let others: Vec<&CallTileData> = data
            .tiles
            .iter()
            .filter(|tile| tile.tile != focused.tile)
            .collect();
        let layout = fit_call_focus(
            focus_aspect(focused),
            f32::from(size.width),
            f32::from(size.height),
            data.strip_visible && !others.is_empty(),
        );
        let focused_tile = call_tile(
            data,
            focused,
            CallTileLayout::new(layout.tile_width, layout.tile_height).active(active),
            window,
            cx,
        );
        let strip = layout.strip.map(|strip| {
            let count = others.len() as f32;
            let tiles: Vec<AnyElement> = others
                .into_iter()
                .map(|tile| {
                    call_tile(
                        data,
                        tile,
                        CallTileLayout::new(STRIP_TILE_WIDTH, STRIP_TILE_HEIGHT).compact(),
                        window,
                        cx,
                    )
                })
                .collect();
            let (tile_length, available) = match strip {
                CallStrip::Side => (STRIP_TILE_HEIGHT, f32::from(size.height)),
                CallStrip::Below => (STRIP_TILE_WIDTH, f32::from(size.width)),
            };
            let overflows = count * (tile_length + CALL_TILE_GAP) - CALL_TILE_GAP > available;
            div()
                .id("call-focus-strip")
                .flex()
                .flex_none()
                .gap(px(CALL_TILE_GAP))
                .map(|element| match strip {
                    CallStrip::Side => element
                        .flex_col()
                        .w(px(STRIP_TILE_WIDTH))
                        .max_h_full()
                        .overflow_y_scroll(),
                    CallStrip::Below => element
                        .flex_row()
                        .h(px(STRIP_TILE_HEIGHT))
                        .max_w_full()
                        .overflow_x_scroll(),
                })
                .when(!overflows, |element| element.justify_center())
                .children(tiles)
        });
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(CALL_TILE_GAP))
            .map(|row| {
                if layout.strip == Some(CallStrip::Side) {
                    row.flex_row()
                } else {
                    row.flex_col()
                }
            })
            .child(focused_tile)
            .children(strip)
            .into_any_element()
    })
    .into_any_element()
}
