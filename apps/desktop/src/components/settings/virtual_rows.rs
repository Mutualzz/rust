use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, Pixels, ScrollHandle, Window, canvas, div, prelude::*, px};

const OVERSCAN: f32 = 300.0;
const FALLBACK_VIEWPORT: f32 = 800.0;

pub struct VirtualRowsProps<'scroll> {
    pub id: ElementId,
    pub scroll: &'scroll ScrollHandle,
    pub row_count: usize,
    pub row_height: f32,
    pub row_gap: f32,
}

fn visible_rows(
    scroll_top: f32,
    viewport: f32,
    content_top: f32,
    row_count: usize,
    row_pitch: f32,
) -> Range<usize> {
    let first = ((scroll_top - content_top - OVERSCAN) / row_pitch).floor();
    let last = ((scroll_top + viewport - content_top + OVERSCAN) / row_pitch).ceil();
    let first = (first.max(0.0) as usize).min(row_count);
    let last = (last.max(0.0) as usize).min(row_count);
    first..last
}

pub fn virtual_rows(
    props: VirtualRowsProps,
    mut render_row: impl FnMut(usize, &mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let VirtualRowsProps {
        id,
        scroll,
        row_count,
        row_height,
        row_gap,
    } = props;
    let content_top: Rc<Cell<Option<Pixels>>> = window
        .use_keyed_state(id, cx, |_window, _cx| Rc::new(Cell::new(None)))
        .read(cx)
        .clone();
    let row_pitch = row_height + row_gap;
    let total = (row_count as f32 * row_pitch - row_gap).max(0.0);
    let viewport = f32::from(scroll.bounds().size.height);
    let range = visible_rows(
        -f32::from(scroll.offset().y),
        if viewport > 0.0 {
            viewport
        } else {
            FALLBACK_VIEWPORT
        },
        f32::from(content_top.get().unwrap_or_default()),
        row_count,
        row_pitch,
    );
    let rows: Vec<AnyElement> = range
        .map(|index| {
            let row = render_row(index, window, cx);
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(index as f32 * row_pitch))
                .h(px(row_height))
                .child(row)
                .into_any_element()
        })
        .collect();
    let measure_scroll = scroll.clone();
    div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(total))
        .child(
            canvas(
                move |bounds, window, _cx| {
                    let top =
                        bounds.top() - measure_scroll.bounds().top() - measure_scroll.offset().y;
                    let moved = content_top
                        .replace(Some(top))
                        .is_none_or(|previous| (previous - top).abs() > px(1.0));
                    if moved {
                        window.request_animation_frame();
                    }
                },
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .children(rows)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_near_the_viewport_are_rendered() {
        assert_eq!(visible_rows(0.0, 600.0, 0.0, 100, 50.0), 0..18);
        assert_eq!(visible_rows(1000.0, 600.0, 0.0, 100, 50.0), 14..38);
        assert_eq!(visible_rows(0.0, 600.0, 2000.0, 100, 50.0), 0..0);
        assert_eq!(visible_rows(0.0, 600.0, 0.0, 3, 50.0), 0..3);
        assert_eq!(visible_rows(9000.0, 600.0, 0.0, 3, 50.0), 3..3);
    }
}
