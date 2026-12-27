use gpui::{FocusHandle, InteractiveElement, MouseButton};

pub trait FocusOnMouseDown: InteractiveElement + Sized {
    fn focus_on_mouse_down(self, focus_handle: FocusHandle) -> Self {
        self.on_mouse_down(MouseButton::Left, move |_event, window, cx| {
            if !window.default_prevented() {
                window.focus(&focus_handle, cx);
                window.prevent_default();
            }
        })
    }
}

impl<Element: InteractiveElement> FocusOnMouseDown for Element {}
