use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Entity, FocusHandle, Focusable, Modifiers, Pixels, Point, SharedString,
    TestAppContext, VisualTestContext, div, point, prelude::*, px,
};
use mutualzz_ui::{Input, InputNumber, InputNumberProps, InputProps, InputState, InputType};

struct Host {
    container_focus: FocusHandle,
    value: SharedString,
    field: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = self.field.clone();
        let host = cx.entity().downgrade();
        div()
            .track_focus(&self.container_focus)
            .w(px(400.0))
            .p(px(20.0))
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, _| field.set(bounds.first().copied()))
            .child(
                InputNumber::new(
                    "number",
                    self.value.clone(),
                    InputNumberProps {
                        full_width: true,
                        ..InputNumberProps::default()
                    },
                )
                .on_change(move |value, _window, cx| {
                    host.update(cx, |host, cx| {
                        host.value = value;
                        cx.notify();
                    })
                    .ok();
                }),
            )
    }
}

fn open_host(cx: &mut TestAppContext) -> (Entity<Host>, Bounds<Pixels>, &mut VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let field = Rc::new(Cell::new(None));
    let host_field = field.clone();
    let (host, cx) = cx.add_window_view(|_window, cx| Host {
        container_focus: cx.focus_handle(),
        value: "5".into(),
        field: host_field,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = field.get().expect("field laid out");
    (host, bounds, cx)
}

fn value(host: &Entity<Host>, cx: &mut VisualTestContext) -> String {
    cx.update(|_window, cx| host.read(cx).value.to_string())
}

fn click(position: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_click(position, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn typing_after_clicking_the_edge_changes_the_value(cx: &mut TestAppContext) {
    let (host, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(1.0), bounds.center().y), cx);
    cx.simulate_keystrokes("end");
    cx.simulate_input("2");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "52");
}

#[gpui::test]
fn arrow_keys_step_the_value(cx: &mut TestAppContext) {
    let (host, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(1.0), bounds.center().y), cx);
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "6");
    cx.simulate_keystrokes("down down");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "4");
}

#[gpui::test]
fn the_spinner_buttons_step_the_value(cx: &mut TestAppContext) {
    let (host, bounds, cx) = open_host(cx);
    click(
        point(bounds.right() - px(16.0), bounds.center().y - px(5.0)),
        cx,
    );
    assert_eq!(value(&host, cx), "6");
    click(
        point(bounds.right() - px(16.0), bounds.center().y + px(5.0)),
        cx,
    );
    assert_eq!(value(&host, cx), "5");
}

#[gpui::test]
fn backspace_deletes_the_character_before_the_cursor(cx: &mut TestAppContext) {
    let (host, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(1.0), bounds.center().y), cx);
    cx.simulate_keystrokes("end");
    cx.simulate_input("23");
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "52");
    cx.simulate_keystrokes("backspace backspace");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "");
}

#[gpui::test]
fn delete_removes_the_character_after_the_cursor(cx: &mut TestAppContext) {
    let (host, bounds, cx) = open_host(cx);
    click(point(bounds.left() + px(1.0), bounds.center().y), cx);
    cx.simulate_keystrokes("end");
    cx.simulate_input("7");
    cx.simulate_keystrokes("home delete");
    cx.run_until_parked();
    assert_eq!(value(&host, cx), "7");
}

#[gpui::test]
fn backspace_works_in_a_plain_number_input(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let input = cx.new(|cx| InputState::new(cx).with_type(InputType::Number));
    let host_input = input.clone();
    let (_view, cx) = cx.add_window_view(|_window, cx| PlainHost {
        container_focus: cx.focus_handle(),
        input: host_input,
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let focus_handle = input.read(cx).focus_handle(cx);
        window.focus(&focus_handle, cx);
    });
    cx.simulate_input("1990");
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_window, cx| input.read(cx).text().to_owned()),
        "199"
    );
}

struct PlainHost {
    container_focus: FocusHandle,
    input: Entity<InputState>,
}

impl Render for PlainHost {
    fn render(&mut self, _window: &mut gpui::Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.container_focus)
            .w(px(400.0))
            .child(Input::new(
                "plain-number",
                &self.input,
                InputProps::default(),
            ))
    }
}
