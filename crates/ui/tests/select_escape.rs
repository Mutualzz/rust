use gpui::{
    Context, FocusHandle, KeyDownEvent, Modifiers, SharedString, TestAppContext, Window, div,
    point, prelude::*, px,
};
use mutualzz_ui::{Select, SelectOption, SelectProps};

struct EscapeHost {
    focus_handle: FocusHandle,
    escapes: usize,
}

impl Render for EscapeHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = ["One", "Two"]
            .iter()
            .map(|option| SelectOption {
                value: SharedString::new_static(option),
                label: SharedString::new_static(option),
                variant: None,
                content: None,
            })
            .collect();
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|host, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    host.escapes += 1;
                    cx.notify();
                }
            }))
            .size_full()
            .child(div().w(px(200.0)).child(Select::new(
                "escape-select",
                SelectProps::default(),
                options,
                None,
            )))
    }
}

#[gpui::test]
fn escape_closes_an_open_select_without_reaching_its_parent(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let (host, window) = cx.add_window_view(|_window, cx| EscapeHost {
        focus_handle: cx.focus_handle(),
        escapes: 0,
    });
    window.update(|window, cx| {
        let handle = host.read(cx).focus_handle.clone();
        window.focus(&handle, cx);
    });
    window.run_until_parked();

    window.simulate_click(point(px(20.0), px(10.0)), Modifiers::none());
    window.run_until_parked();
    assert!(!window.update(|window, cx| host.read(cx).focus_handle.is_focused(window)));

    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert_eq!(host.read_with(window, |host, _cx| host.escapes), 0);
    assert!(window.update(|window, cx| host.read(cx).focus_handle.is_focused(window)));

    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert_eq!(host.read_with(window, |host, _cx| host.escapes), 1);
}
