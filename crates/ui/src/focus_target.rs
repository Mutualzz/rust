use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, ElementId, FocusHandle, Global, Hsla, KeyBinding,
    KeyDownEvent, Keystroke, NoAction, Pixels, WeakFocusHandle, Window, div, point, prelude::*, px,
};

use crate::use_theme::ActiveTheme;

const KEY_CONTEXT: &str = "FocusTarget";
const FOCUS_RING_WIDTH: f32 = 2.0;
const MAX_TAB_STEPS: usize = 1024;

pub(crate) type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type KeyHandler = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub(crate) struct FocusTarget {
    handle: FocusHandle,
    focused: bool,
    ring_visible: bool,
}

impl FocusTarget {
    pub(crate) fn new(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let handle = window
            .use_keyed_state(
                ElementId::from((id.clone(), "focus-target")),
                cx,
                |_window, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
        Self::with_handle(handle, window)
    }

    pub(crate) fn with_handle(handle: FocusHandle, window: &Window) -> Self {
        let focused = handle.is_focused(window);
        Self {
            handle,
            focused,
            ring_visible: focused && window.last_input_was_keyboard(),
        }
    }

    pub(crate) fn is_focused(&self) -> bool {
        self.focused
    }

    pub(crate) fn ring_overlay(&self, color: Hsla, radius: Pixels, gap: f32) -> Option<AnyElement> {
        let reach = gap + FOCUS_RING_WIDTH;
        self.ring_visible.then(|| {
            div()
                .absolute()
                .top(px(-reach))
                .left(px(-reach))
                .right(px(-reach))
                .bottom(px(-reach))
                .rounded(radius + px(reach))
                .border(px(FOCUS_RING_WIDTH))
                .border_color(color)
                .into_any_element()
        })
    }

    pub(crate) fn ring(&self, color: Hsla, width: f32) -> Option<BoxShadow> {
        self.ring_visible.then(|| BoxShadow {
            color,
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(width),
            inset: false,
        })
    }

    pub(crate) fn button_ring(&self, color: Hsla) -> Option<BoxShadow> {
        self.ring(color, FOCUS_RING_WIDTH)
    }

    fn area(&self) -> gpui::Stateful<gpui::Div> {
        div()
            .id("focus-target")
            .absolute()
            .left_0()
            .top_0()
            .w_0()
            .h_full()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.handle)
    }

    pub(crate) fn key_element(self, on_key: KeyHandler) -> AnyElement {
        self.area()
            .on_key_down(move |event, window, cx| on_key(event, window, cx))
            .into_any_element()
    }

    pub(crate) fn element(self, on_click: ClickHandler) -> AnyElement {
        self.area()
            .on_key_down(|event: &KeyDownEvent, _window, cx| {
                if is_activation(&event.keystroke) {
                    cx.stop_propagation();
                }
            })
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .into_any_element()
    }
}

#[derive(IntoElement)]
pub struct KeyTarget {
    id: ElementId,
    radius: Pixels,
    ring_offset: f32,
    show_ring: bool,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
    on_key: Option<KeyHandler>,
}

impl KeyTarget {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            radius: px(0.0),
            ring_offset: 0.0,
            show_ring: true,
            focus_handle: None,
            on_click: None,
            on_key: None,
        }
    }

    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }

    pub fn ring_offset(mut self, ring_offset: f32) -> Self {
        self.ring_offset = ring_offset;
        self
    }

    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    pub fn show_ring(mut self, show_ring: bool) -> Self {
        self.show_ring = show_ring;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn on_key(
        mut self,
        handler: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_key = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for KeyTarget {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target = match self.focus_handle {
            Some(handle) => FocusTarget::with_handle(handle, window),
            None => FocusTarget::new(&self.id, window, cx),
        };
        let ring = target
            .ring_overlay(cx.theme().colors.primary, self.radius, self.ring_offset)
            .filter(|_ring| self.show_ring);
        let area = match (self.on_key, self.on_click) {
            (Some(on_key), _) => Some(target.key_element(on_key)),
            (None, Some(on_click)) => Some(target.element(on_click)),
            (None, None) => None,
        };
        div()
            .id(self.id)
            .absolute()
            .inset_0()
            .children(ring)
            .children(area)
    }
}

fn is_activation(keystroke: &Keystroke) -> bool {
    matches!(keystroke.key.as_str(), "enter" | "space") && !keystroke.modifiers.modified()
}

#[derive(Default)]
struct FocusTraps(Vec<WeakFocusHandle>);

impl Global for FocusTraps {}

pub(crate) fn register_trap(handle: &FocusHandle, cx: &mut App) {
    let traps = cx.default_global::<FocusTraps>();
    traps.0.retain(|trap| trap.upgrade().is_some());
    traps.0.push(handle.downgrade());
}

fn active_trap(window: &Window, cx: &App) -> Option<FocusHandle> {
    let focused = window.focused(cx);
    cx.try_global::<FocusTraps>()?
        .0
        .iter()
        .rev()
        .filter_map(WeakFocusHandle::upgrade)
        .filter(|trap| trap.is_rendered(window))
        .find(|trap| {
            focused
                .as_ref()
                .is_none_or(|focused| trap.contains(focused, window))
        })
}

fn move_focus(step: impl Fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
    let Some(trap) = active_trap(window, cx) else {
        step(window, cx);
        return;
    };
    let previous = window.focused(cx);
    let mut first = None;
    for _ in 0..MAX_TAB_STEPS {
        step(window, cx);
        let Some(focused) = window.focused(cx) else {
            break;
        };
        if focused != trap && trap.contains(&focused, window) {
            return;
        }
        match &first {
            None => first = Some(focused),
            Some(first) if *first == focused => break,
            Some(_) => {}
        }
    }
    if let Some(previous) = previous {
        window.focus(&previous, cx);
    }
}

pub fn focus_next(window: &mut Window, cx: &mut App) {
    move_focus(|window, cx| window.focus_next(cx), window, cx);
}

pub fn focus_previous(window: &mut Window, cx: &mut App) {
    move_focus(|window, cx| window.focus_prev(cx), window, cx);
}

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys(
        ["enter", "space"].map(|key| KeyBinding::new(key, NoAction {}, Some(KEY_CONTEXT))),
    );
    cx.observe_keystrokes(|event, window, cx| {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if event.action.is_some()
            || keystroke.key != "tab"
            || modifiers.control
            || modifiers.alt
            || modifiers.platform
            || modifiers.function
        {
            return;
        }
        if modifiers.shift {
            focus_previous(window, cx);
        } else {
            focus_next(window, cx);
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_enter_and_space_activate() {
        let keystroke = |source: &'static str| Keystroke::parse(source).expect("keystroke");
        assert!(is_activation(&keystroke("enter")));
        assert!(is_activation(&keystroke("space")));
        assert!(!is_activation(&keystroke("ctrl-enter")));
        assert!(!is_activation(&keystroke("tab")));
    }
}
