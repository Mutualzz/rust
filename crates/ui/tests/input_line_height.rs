use std::cell::Cell;
use std::rc::Rc;

use gpui::{Entity, Pixels, TestAppContext, div, point, prelude::*, px, relative, size};
use mutualzz_ui::InputState;

const FONT_SIZE: f32 = 16.0;
const LINE_HEIGHT: f32 = 1.4;

#[gpui::test]
fn multiline_field_is_as_tall_as_its_own_line_height(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let input: Entity<InputState> = cx.new(|cx| {
        InputState::new(cx)
            .with_placeholder("Message #General")
            .with_multiline(1, None)
    });
    let window = cx.add_empty_window();
    let captured: Rc<Cell<Option<Pixels>>> = Rc::new(Cell::new(None));
    for _ in 0..2 {
        let captured = captured.clone();
        let input = input.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(800.), px(800.)),
            move |_, _| {
                div()
                    .flex()
                    .flex_col()
                    .w(px(300.))
                    .text_size(px(FONT_SIZE))
                    .line_height(relative(LINE_HEIGHT))
                    .on_children_prepainted(move |bounds, _, _| {
                        captured.set(bounds.first().map(|bounds| bounds.size.height));
                    })
                    .child(input)
                    .into_any_element()
            },
        );
    }
    assert_eq!(
        captured.get().expect("input was laid out"),
        px((FONT_SIZE * LINE_HEIGHT).round())
    );
}
