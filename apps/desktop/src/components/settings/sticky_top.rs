use std::cell::Cell;
use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, ElementId, Pixels, ScrollHandle, Window, div, prelude::*, px};

#[derive(Default)]
struct StickyMetrics {
    content_top: Cell<Pixels>,
    container_height: Cell<Pixels>,
    bar_height: Cell<Pixels>,
}

fn sticky_offset(
    scroll_top: Pixels,
    content_top: Pixels,
    container_height: Pixels,
    bar_height: Pixels,
) -> Pixels {
    let limit = (container_height - bar_height).max(px(0.0));
    (scroll_top - content_top).clamp(px(0.0), limit)
}

pub fn sticky_top(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    gap: Pixels,
    bar: AnyElement,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let metrics: Rc<StickyMetrics> = window
        .use_keyed_state(id, cx, |_window, _cx| Rc::new(StickyMetrics::default()))
        .read(cx)
        .clone();
    let offset = sticky_offset(
        -scroll.offset().y,
        metrics.content_top.get(),
        metrics.container_height.get(),
        metrics.bar_height.get(),
    );
    let bar_metrics = metrics.clone();
    let measure_scroll = scroll.clone();
    let spacer = metrics.bar_height.get();
    div()
        .flex()
        .flex_col()
        .w_full()
        .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, window, _cx| {
            let Some(container) = children.first() else {
                return;
            };
            let top = container.top() - measure_scroll.bounds().top() - measure_scroll.offset().y;
            let moved = metrics.content_top.replace(top) != top;
            let resized =
                metrics.container_height.replace(container.size.height) != container.size.height;
            if moved || resized {
                window.request_animation_frame();
            }
        })
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .w_full()
                .gap(gap)
                .child(div().flex_none().h(spacer))
                .child(content)
                .child(
                    div()
                        .absolute()
                        .top(offset)
                        .left_0()
                        .right_0()
                        .occlude()
                        .on_children_prepainted(
                            move |children: Vec<Bounds<Pixels>>, window, _cx| {
                                let Some(bar) = children.first() else {
                                    return;
                                };
                                let height = bar.size.height;
                                if bar_metrics.bar_height.replace(height) != height {
                                    window.request_animation_frame();
                                }
                            },
                        )
                        .child(bar),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_follows_the_scroll_inside_its_container() {
        assert_eq!(
            sticky_offset(px(0.0), px(40.0), px(500.0), px(60.0)),
            px(0.0)
        );
        assert_eq!(
            sticky_offset(px(140.0), px(40.0), px(500.0), px(60.0)),
            px(100.0)
        );
        assert_eq!(
            sticky_offset(px(900.0), px(40.0), px(500.0), px(60.0)),
            px(440.0)
        );
    }
}
