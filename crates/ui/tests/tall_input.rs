use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Modifiers, Pixels, TestAppContext, Window, div,
    point, prelude::*, px,
};
use mutualzz_ui::{Input, InputAtoms, InputProps, InputState};

struct NoAtoms;

impl InputAtoms for NoAtoms {
    fn ranges(&self, _text: &str) -> Vec<Range<usize>> {
        Vec::new()
    }

    fn render(&self, _source: &str, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
        None
    }
}

struct Host {
    input: Entity<InputState>,
    field: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let field = self.field.clone();
        div()
            .w(px(500.0))
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, _| field.set(bounds.first().copied()))
            .child(
                Input::new(
                    "tall-input",
                    &self.input,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .padding(px(8.0))
                .min_height(px(80.0))
                .align_start(),
            )
    }
}

#[gpui::test]
fn a_tall_markdown_field_takes_typing_from_anywhere_inside_it(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let input = cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(Rc::new(NoAtoms))
            .with_multiline(1, None)
            .with_placeholder("Write something about your space...")
    });
    let field = Rc::new(Cell::new(None));
    let host_input = input.clone();
    let host_field = field.clone();
    let (_view, cx) = cx.add_window_view(|_window, _cx| Host {
        input: host_input,
        field: host_field,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = field.get().expect("field laid out");
    let middle = point(bounds.center().x, bounds.top() + bounds.size.height * 0.75);
    cx.simulate_click(middle, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_input("hello");
    cx.run_until_parked();
    assert_eq!(
        input.read_with(cx, |input, _cx| input.text().to_owned()),
        "hello"
    );
}
