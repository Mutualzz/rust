use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::voice::{CALL_TILE_GAP, fit_call_grid};

use super::CallStageData;
use super::call_tile::{CallTileLayout, call_tile};
use crate::components::measured::measured;

pub fn call_grid(
    data: &CallStageData,
    active: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    measured("call-grid", window, cx, |size, window, cx| {
        let height = f32::from(size.height);
        let Some(layout) = fit_call_grid(data.tiles.len(), f32::from(size.width), height) else {
            return div().into_any_element();
        };
        let columns = layout.columns as f32;
        let rows = data.tiles.len().div_ceil(layout.columns) as f32;
        let overflows = rows * (layout.tile_height + CALL_TILE_GAP) - CALL_TILE_GAP > height;
        let tiles: Vec<AnyElement> = data
            .tiles
            .iter()
            .map(|tile| {
                call_tile(
                    data,
                    tile,
                    CallTileLayout::new(layout.tile_width, layout.tile_height).active(active),
                    window,
                    cx,
                )
            })
            .collect();
        div()
            .id("call-grid-scroll")
            .flex()
            .flex_row()
            .size_full()
            .justify_center()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .map(|grid| {
                if overflows {
                    grid.items_start()
                } else {
                    grid.items_center()
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .flex_none()
                    .justify_center()
                    .gap(px(CALL_TILE_GAP))
                    .w(px(
                        columns * layout.tile_width + (columns - 1.0) * CALL_TILE_GAP
                    ))
                    .children(tiles),
            )
            .into_any_element()
    })
    .into_any_element()
}
