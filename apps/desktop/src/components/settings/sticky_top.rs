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
    sticky(id.into(), scroll, gap, bar, Some(content), window, cx)
}

pub fn sticky_column(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    column: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    sticky(id.into(), scroll, px(0.0), column, None, window, cx)
}

fn sticky(
    id: ElementId,
    scroll: &ScrollHandle,
    gap: Pixels,
    bar: AnyElement,
    content: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let fills_parent = content.is_none();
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
        .when(fills_parent, |outer| outer.flex_grow(1.0).flex_shrink_0())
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
                .when(fills_parent, |container| {
                    container.flex_grow(1.0).flex_shrink_0()
                })
                .gap(gap)
                .child(div().flex_none().h(spacer))
                .children(content)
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
    use gpui::{Context, Render, TestAppContext, point, size};

    use super::*;

    const ROW_HEIGHT: f32 = 1000.0;
    const COLUMN_HEIGHT: f32 = 100.0;
    const VIEWPORT_HEIGHT: f32 = 400.0;

    struct Host {
        scroll: ScrollHandle,
    }

    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let column = div()
                .debug_selector(|| "column".to_owned())
                .w_full()
                .h(px(COLUMN_HEIGHT))
                .into_any_element();
            let column = sticky_column("column", &self.scroll, column, window, cx);
            div()
                .id("scroll")
                .flex()
                .flex_col()
                .w_full()
                .h(px(VIEWPORT_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_none()
                                .w(px(190.0))
                                .child(column),
                        )
                        .child(div().flex_1().h(px(ROW_HEIGHT))),
                )
        }
    }

    #[gpui::test]
    fn a_column_stays_in_view_next_to_taller_content(cx: &mut TestAppContext) {
        cx.update(mutualzz_ui::init);
        let (host, cx) = cx.add_window_view(|_window, _cx| Host {
            scroll: ScrollHandle::new(),
        });
        cx.simulate_resize(size(px(800.0), px(VIEWPORT_HEIGHT)));
        for scroll_top in [0.0, 300.0, 600.0] {
            host.update(cx, |host, cx| {
                host.scroll.set_offset(point(px(0.0), px(-scroll_top)));
                cx.notify();
            });
            for _ in 0..4 {
                cx.run_until_parked();
                cx.update(|window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
            }
            let bounds = cx.debug_bounds("column").expect("the column is painted");
            assert_eq!(bounds.top(), px(0.0), "scrolled to {scroll_top}");
            assert_eq!(bounds.size, size(px(190.0), px(COLUMN_HEIGHT)));
        }
    }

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
