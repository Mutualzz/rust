use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Entity, Focusable, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, div, point, prelude::*, px,
};
use mutualzz_ui::{FocusOnMouseDown, InputState};

const WRAPPER_PADDING: f32 = 24.0;
const BUTTON_SIZE: f32 = 20.0;

struct Host {
    container_focus: gpui::FocusHandle,
    input: Entity<InputState>,
    wrapper: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wrapper = self.wrapper.clone();
        div()
            .track_focus(&self.container_focus)
            .w(px(400.0))
            .on_children_prepainted(move |bounds, _, _| wrapper.set(bounds.first().copied()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .p(px(WRAPPER_PADDING))
                    .focus_on_mouse_down(self.input.read(cx).focus_handle(cx))
                    .child(div().flex_1().min_w_0().child(self.input.clone()))
                    .child(
                        div()
                            .size(px(BUTTON_SIZE))
                            .on_mouse_down(MouseButton::Left, |_event, window, _cx| {
                                window.prevent_default()
                            }),
                    ),
            )
    }
}

fn open_host(
    cx: &mut TestAppContext,
) -> (Entity<InputState>, Bounds<Pixels>, &mut VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let input = cx.new(InputState::new);
    let wrapper = Rc::new(Cell::new(None));
    let host_input = input.clone();
    let host_wrapper = wrapper.clone();
    let (_view, cx) = cx.add_window_view(|_window, cx| Host {
        container_focus: cx.focus_handle(),
        input: host_input,
        wrapper: host_wrapper,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = wrapper.get().expect("wrapper laid out");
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
fn clicking_the_wrapper_padding_focuses_the_input(cx: &mut TestAppContext) {
    let (input, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(4.0), bounds.top() + px(4.0)), cx);
    assert!(is_focused(&input, cx));
}

#[gpui::test]
fn a_child_that_prevents_default_keeps_the_input_unfocused(cx: &mut TestAppContext) {
    let (input, bounds, cx) = open_host(cx);
    click(
        point(
            bounds.right() - px(WRAPPER_PADDING + BUTTON_SIZE / 2.0),
            bounds.center().y,
        ),
        cx,
    );
    assert!(!is_focused(&input, cx));
}
