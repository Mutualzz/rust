use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Pixels, TestAppContext, Window, div, point, prelude::*, px, size,
};
use mutualzz_ui::{InputAtoms, InputState};

const FIELD_WIDTH: f32 = 160.0;
const LONG_PLACEHOLDER: &str = "Message #a-really-long-channel-name-that-cannot-fit in this space";

struct NoAtoms;

impl InputAtoms for NoAtoms {
    fn ranges(&self, _text: &str) -> Vec<Range<usize>> {
        Vec::new()
    }

    fn render(&self, _source: &str, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
        None
    }
}

fn field_height(cx: &mut TestAppContext, markdown: bool, placeholder: &'static str) -> Pixels {
    cx.update(mutualzz_ui::init);
    let input: Entity<InputState> = cx.new(|cx| {
        let input = InputState::new(cx)
            .with_placeholder(placeholder)
            .with_multiline(1, None);
        if markdown {
            input.with_atoms(Rc::new(NoAtoms))
        } else {
            input
        }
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
                    .w(px(FIELD_WIDTH))
                    .on_children_prepainted(move |bounds, _, _| {
                        captured.set(bounds.first().map(|bounds| bounds.size.height));
                    })
                    .child(input)
                    .into_any_element()
            },
        );
    }
    captured.get().expect("input was laid out")
}

#[gpui::test]
fn markdown_placeholder_stays_on_one_line(cx: &mut TestAppContext) {
    let short = field_height(cx, true, "Message");
    let long = field_height(cx, true, LONG_PLACEHOLDER);
    assert_eq!(short, long);
}

#[gpui::test]
fn plain_textarea_placeholder_still_wraps(cx: &mut TestAppContext) {
    let short = field_height(cx, false, "Message");
    let long = field_height(cx, false, LONG_PLACEHOLDER);
    assert!(long > short);
}
