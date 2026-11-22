use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Pixels, TestAppContext, div, point, prelude::*, px, size};

const ROW_WIDTH: f32 = 200.0;
const ICON_WIDTH: f32 = 40.0;

fn text_bounds(cx: &mut TestAppContext, text: &'static str) -> Bounds<Pixels> {
    let window = cx.add_empty_window();
    let captured: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    for _ in 0..2 {
        let captured = captured.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(800.), px(800.)),
            move |_, _| {
                div()
                    .flex()
                    .flex_row()
                    .w(px(ROW_WIDTH))
                    .on_children_prepainted(move |bounds, _, _| {
                        captured.set(bounds.get(1).copied());
                    })
                    .child(div().flex_none().w(px(ICON_WIDTH)).h(px(10.)))
                    .child(div().flex().flex_col().child(text))
                    .into_any_element()
            },
        );
    }
    captured.get().expect("text was laid out")
}

#[gpui::test]
fn text_in_a_flex_row_wraps_instead_of_overflowing(cx: &mut TestAppContext) {
    let bounds = text_bounds(
        cx,
        "This emoji is from you, you can use it in any chats and more words",
    );
    assert!(
        bounds.size.width <= px(ROW_WIDTH - ICON_WIDTH),
        "text overflowed: {:?}",
        bounds.size.width
    );
    assert!(bounds.right() <= px(ROW_WIDTH));
}

#[gpui::test]
fn text_never_shrinks_below_its_longest_word(cx: &mut TestAppContext) {
    let short = text_bounds(cx, "a b c");
    let long_word = text_bounds(cx, "a supercalifragilisticexpialidocious b");
    assert!(long_word.size.width > short.size.width);
}

struct FixedWidthList {
    row: Rc<Cell<Option<Bounds<Pixels>>>>,
    single_line: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl gpui::Render for FixedWidthList {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let row = self.row.clone();
        let single_line = self.single_line.clone();
        div()
            .size_full()
            .child(
                div()
                    .on_children_prepainted(move |bounds, _, _| {
                        single_line.set(bounds.first().copied());
                    })
                    .child(div().flex().child("720p")),
            )
            .child(gpui::deferred(
                gpui::anchored().position(point(px(0.), px(100.))).child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(LIST_WIDTH))
                        .on_children_prepainted(move |bounds, _, _| {
                            row.set(bounds.first().copied());
                        })
                        .child(div().flex().child("720p · 15 fps")),
                ),
            ))
    }
}

const LIST_WIDTH: f32 = 400.0;

#[gpui::test]
fn text_in_a_fixed_width_dropdown_keeps_its_full_width(cx: &mut TestAppContext) {
    let row = Rc::new(Cell::new(None));
    let single_line = Rc::new(Cell::new(None));
    let view_row = row.clone();
    let view_single_line = single_line.clone();
    let (_view, cx) = cx.add_window_view(|_window, _cx| FixedWidthList {
        row: view_row,
        single_line: view_single_line,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let row = row.get().expect("row was laid out");
    let single_line = single_line.get().expect("reference was laid out");
    assert_eq!(row.size.width, px(LIST_WIDTH));
    assert_eq!(
        row.size.height, single_line.size.height,
        "the option text wrapped at its longest word"
    );
}
