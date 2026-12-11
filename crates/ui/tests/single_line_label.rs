use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Pixels, TestAppContext, div, point, prelude::*, px, size};

const ROW_WIDTH: f32 = 300.0;

fn label_bounds(
    cx: &mut TestAppContext,
    words: &'static [&'static str],
    line_clips: bool,
) -> Bounds<Pixels> {
    let window = cx.add_empty_window();
    let captured: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    for _ in 0..2 {
        let captured = captured.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(800.), px(800.)),
            move |_, _| {
                let line = div()
                    .flex()
                    .flex_row()
                    .flex_nowrap()
                    .when(line_clips, |line| line.overflow_hidden())
                    .items_baseline()
                    .min_w_0()
                    .children(
                        words
                            .iter()
                            .map(|word| div().flex_none().whitespace_nowrap().child(*word)),
                    );
                div()
                    .flex()
                    .flex_row()
                    .w(px(ROW_WIDTH))
                    .on_children_prepainted(move |bounds, _, _| {
                        captured.set(bounds.first().copied());
                    })
                    .child(
                        div().min_w_0().whitespace_nowrap().overflow_hidden().child(
                            div()
                                .relative()
                                .min_w_0()
                                .max_h(px(20.))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .child(line),
                                ),
                        ),
                    )
                    .child(div().flex_none().w(px(20.)).h(px(10.)))
                    .into_any_element()
            },
        );
    }
    captured.get().expect("label was laid out")
}

#[gpui::test]
fn single_line_label_keeps_its_full_width(cx: &mut TestAppContext) {
    let clipped = label_bounds(cx, &["Welcome ", "to ", "the ", "space"], true);
    let open = label_bounds(cx, &["Welcome ", "to ", "the ", "space"], false);
    assert_eq!(clipped.size.width, open.size.width);
    assert!(clipped.size.width > px(150.));
}
