use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Context, FocusHandle, Modifiers, Render, TestAppContext, VisualTestContext, Window, div,
    point, prelude::*, px,
};
use mutualzz_ui::{
    Button, ButtonProps, Checkbox, CheckboxProps, KeyTarget, Modal, Popover, PopoverPlacement,
    PopoverProps, Slider, SliderProps,
};

gpui::actions!(focus_target_test, [Submit]);

type Log = Rc<RefCell<Vec<String>>>;

struct Form {
    log: Log,
    root: FocusHandle,
    modal_open: bool,
}

fn logging_button(id: &'static str, log: &Log, disabled: bool) -> Button {
    let log = log.clone();
    Button::new(
        id,
        id,
        ButtonProps {
            disabled,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, _cx| log.borrow_mut().push(id.to_owned()))
}

impl Render for Form {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let key_log = self.log.clone();
        let check_log = self.log.clone();
        let submit_log = self.log.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.root)
            .key_context("Form")
            .on_action(move |_: &Submit, _window, _cx| {
                submit_log.borrow_mut().push("submit".to_owned());
            })
            .on_key_down(move |event, _window, _cx| {
                key_log
                    .borrow_mut()
                    .push(format!("parent {}", event.keystroke.key));
            })
            .child(logging_button("first", &self.log, false))
            .child(logging_button("disabled", &self.log, true))
            .child(logging_button("second", &self.log, false))
            .child(Checkbox::new("check", CheckboxProps::default()).on_change(
                move |checked, _window, _cx| {
                    check_log.borrow_mut().push(format!("check {checked}"));
                },
            ))
            .when(self.modal_open, |form| {
                form.child(
                    Modal::new(
                        "modal",
                        Rc::new(|_window: &mut Window, _cx: &mut App| {}),
                        div()
                            .child(logging_button("modal-one", &self.log, false))
                            .child(logging_button("modal-two", &self.log, false)),
                    )
                    .show_close_button(false),
                )
            })
    }
}

fn form(modal_open: bool, cx: &mut TestAppContext) -> (Log, FocusHandle, &mut VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let log = Log::default();
    let view_log = log.clone();
    let (view, cx) = cx.add_window_view(move |_window, cx| Form {
        log: view_log,
        root: cx.focus_handle(),
        modal_open,
    });
    let root = view.read_with(cx, |form, _cx| form.root.clone());
    cx.run_until_parked();
    (log, root, cx)
}

fn press(keys: &'static str, cx: &mut VisualTestContext) {
    for key in keys.split(' ') {
        let keystroke = gpui::Keystroke::parse(key).expect("keystroke");
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
            code: None,
        });
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke,
            code: None,
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn tab_reaches_enabled_controls_in_order(cx: &mut TestAppContext) {
    let (log, root, cx) = form(false, cx);
    cx.update(|window, cx| window.focus(&root, cx));
    cx.run_until_parked();
    press("tab enter tab space tab space", cx);
    let clicks: Vec<String> = log
        .borrow()
        .iter()
        .filter(|entry| !entry.starts_with("parent"))
        .cloned()
        .collect();
    assert_eq!(clicks, ["first", "second", "check true"]);
    press("shift-tab enter", cx);
    assert_eq!(log.borrow().last().map(String::as_str), Some("second"));
}

#[gpui::test]
fn parents_do_not_see_the_keys_that_activate_a_button(cx: &mut TestAppContext) {
    let (log, root, cx) = form(false, cx);
    cx.update(|window, cx| window.focus(&root, cx));
    cx.run_until_parked();
    press("tab enter space escape", cx);
    assert_eq!(
        log.borrow().as_slice(),
        ["parent tab", "first", "first", "parent escape"]
    );
}

#[gpui::test]
fn clicking_a_button_leaves_focus_to_its_parent(cx: &mut TestAppContext) {
    let (log, root, cx) = form(false, cx);
    cx.simulate_click(point(px(6.0), px(6.0)), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(log.borrow().as_slice(), ["first"]);
    assert!(cx.update(|window, _cx| root.is_focused(window)));
}

#[gpui::test]
fn tab_stays_inside_an_open_modal(cx: &mut TestAppContext) {
    let (log, _root, cx) = form(true, cx);
    press("tab enter tab enter tab enter shift-tab enter", cx);
    let clicks: Vec<String> = log
        .borrow()
        .iter()
        .filter(|entry| !entry.starts_with("parent"))
        .cloned()
        .collect();
    assert_eq!(clicks, ["modal-one", "modal-two", "modal-one", "modal-two"]);
}

#[gpui::test]
fn enter_on_a_button_does_not_submit_the_form(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new("enter", Submit, Some("Form"))]);
    });
    let (log, root, cx) = form(false, cx);
    cx.update(|window, cx| window.focus(&root, cx));
    cx.run_until_parked();
    press("enter tab enter", cx);
    assert_eq!(log.borrow().as_slice(), ["submit", "parent tab", "first"]);
}

struct Page {
    log: Log,
    with_modal: bool,
}

impl Render for Page {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        if self.with_modal {
            let close_log = log.clone();
            return div()
                .size_full()
                .child(logging_button("behind", &log, false))
                .child(Modal::new(
                    "modal",
                    Rc::new(move |_window: &mut Window, _cx: &mut App| {
                        close_log.borrow_mut().push("close".to_owned());
                    }),
                    div().size(px(10.0)),
                ));
        }
        let change_log = log.clone();
        let commit_log = log.clone();
        let row_log = log.clone();
        div()
            .size_full()
            .child(div().id("row").relative().size(px(40.0)).child(
                KeyTarget::new("row-key").on_click(move |_event, _window, _cx| {
                    row_log.borrow_mut().push("row".to_owned());
                }),
            ))
            .child(
                Slider::new(
                    "slider",
                    SliderProps {
                        step: 5.0,
                        ..SliderProps::default()
                    },
                    50.0,
                )
                .on_change(move |value, _window, _cx| {
                    change_log.borrow_mut().push(format!("change {value}"));
                })
                .on_change_committed(move |value, _window, _cx| {
                    commit_log.borrow_mut().push(format!("commit {value}"));
                }),
            )
            .child(
                Popover::new(
                    "popover",
                    PopoverProps {
                        placement: Some(PopoverPlacement::Bottom),
                        ..PopoverProps::default()
                    },
                )
                .trigger(div().size(px(20.0)))
                .keyboard_trigger(px(4.0))
                .child(logging_button("inside-popover", &log, false)),
            )
    }
}

fn page(with_modal: bool, cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let log = Log::default();
    let view_log = log.clone();
    let (_view, cx) = cx.add_window_view(move |_window, _cx| Page {
        log: view_log,
        with_modal,
    });
    cx.run_until_parked();
    (log, cx)
}

#[gpui::test]
fn rows_and_sliders_work_from_the_keyboard(cx: &mut TestAppContext) {
    let (log, cx) = page(false, cx);
    press("tab enter tab right home", cx);
    assert_eq!(
        log.borrow().as_slice(),
        ["row", "change 55", "commit 55", "change 0", "commit 0"]
    );
}

#[gpui::test]
fn popover_triggers_open_from_the_keyboard(cx: &mut TestAppContext) {
    let (log, cx) = page(false, cx);
    press("tab tab tab enter", cx);
    press("tab enter", cx);
    assert_eq!(log.borrow().as_slice(), ["inside-popover"]);
}

#[gpui::test]
fn the_modal_close_button_is_reachable(cx: &mut TestAppContext) {
    let (log, cx) = page(true, cx);
    press("tab enter", cx);
    assert_eq!(log.borrow().as_slice(), ["close"]);
}
