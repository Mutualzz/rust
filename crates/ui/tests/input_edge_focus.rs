use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, div,
    point, prelude::*, px,
};
use mutualzz_ui::{Input, InputProps, InputState};

const DECORATOR_SIZE: f32 = 40.0;

struct Host {
    container_focus: gpui::FocusHandle,
    input: Entity<InputState>,
    field: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut gpui::Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let field = self.field.clone();
        div()
            .track_focus(&self.container_focus)
            .w(px(400.0))
            .p(px(20.0))
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, _| field.set(bounds.first().copied()))
            .child(
                Input::new(
                    "edge-input",
                    &self.input,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .end_decorator(div().size(px(DECORATOR_SIZE))),
            )
    }
}

fn open_host(
    cx: &mut TestAppContext,
) -> (Entity<InputState>, Bounds<Pixels>, &mut VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let input = cx.new(InputState::new);
    let field = Rc::new(Cell::new(None));
    let host_input = input.clone();
    let host_field = field.clone();
    let (_view, cx) = cx.add_window_view(|_window, cx| Host {
        container_focus: cx.focus_handle(),
        input: host_input,
        field: host_field,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = field.get().expect("field laid out");
    (input, bounds, cx)
}

fn is_focused(input: &Entity<InputState>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| input.read(cx).is_focused(window))
}

fn click(position: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_click(position, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn clicking_the_top_edge_of_an_input_focuses_it(cx: &mut TestAppContext) {
    let (input, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(60.0), bounds.top() + px(1.0)), cx);
    assert!(is_focused(&input, cx));
}

#[gpui::test]
fn clicking_the_left_edge_of_an_input_focuses_it(cx: &mut TestAppContext) {
    let (input, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(1.0), bounds.center().y), cx);
    assert!(is_focused(&input, cx));
}

#[gpui::test]
fn clicking_a_decorator_leaves_the_input_unfocused(cx: &mut TestAppContext) {
    let (input, bounds, cx) = open_host(cx);
    click(
        point(bounds.right() - px(DECORATOR_SIZE / 2.0), bounds.center().y),
        cx,
    );
    assert!(!is_focused(&input, cx));
}
