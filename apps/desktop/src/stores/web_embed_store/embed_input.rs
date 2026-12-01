use gpui::{
    App, Bounds, DispatchPhase, Hitbox, KeystrokeEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, Window, px,
};

use super::off_screen::{NativeEmbed, PointerAction, PointerInput};
use super::{EmbedContent, EmbedState, WebEmbedStore};

const SCROLL_LINE_HEIGHT: Pixels = px(20.0);

#[derive(Default)]
pub struct EmbedInput {
    hovered: Option<String>,
    pressed: Option<String>,
    keyboard: Option<String>,
}

fn with_native(key: &str, cx: &App, action: impl FnOnce(&NativeEmbed)) {
    if let Some(entry) = cx.global::<WebEmbedStore>().embeds.get(key)
        && let EmbedState::Ready(native) = &entry.state
    {
        action(native);
    }
}

fn is_url(key: &str, cx: &App) -> bool {
    cx.global::<WebEmbedStore>()
        .embeds
        .get(key)
        .is_some_and(|entry| matches!(entry.content, EmbedContent::Url(_)))
}

fn can_scroll(key: &str, cx: &App) -> bool {
    let mut scrollable = false;
    with_native(key, cx, |native| scrollable = native.can_scroll());
    scrollable
}

fn input(cx: &mut App) -> &mut EmbedInput {
    &mut cx.global_mut::<WebEmbedStore>().input
}

fn release_keyboard(cx: &mut App) {
    if let Some(key) = input(cx).keyboard.take() {
        with_native(&key, cx, |native| native.set_focused(false));
    }
}

fn local(position: Point<Pixels>, bounds: Bounds<Pixels>) -> (f32, f32) {
    (
        f32::from(position.x - bounds.origin.x),
        f32::from(position.y - bounds.origin.y),
    )
}

pub fn forward_keystrokes(cx: &mut App) {
    cx.intercept_keystrokes(|event: &KeystrokeEvent, window, cx| {
        let Some(key) = cx.global::<WebEmbedStore>().input.keyboard.clone() else {
            return;
        };
        let is_shown = cx
            .global::<WebEmbedStore>()
            .embeds
            .get(&key)
            .is_some_and(|entry| entry.applied.is_some());
        if !is_shown || window.focused(cx).is_some() || event.keystroke.key == "escape" {
            release_keyboard(cx);
            return;
        }
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        with_native(&key, cx, |native| {
            native.press_key(&event.keystroke);
        });
        cx.stop_propagation();
    })
    .detach();
}

pub fn listen(key: &str, bounds: Bounds<Pixels>, hitbox: &Hitbox, window: &mut Window) {
    let down_key = key.to_owned();
    let down_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let hovered = down_hitbox.is_hovered(window);
        if phase == DispatchPhase::Capture {
            if !hovered && input(cx).keyboard.as_deref() == Some(down_key.as_str()) {
                release_keyboard(cx);
            }
            return;
        }
        if !hovered || event.button != MouseButton::Left {
            return;
        }
        input(cx).pressed = Some(down_key.clone());
        if is_url(&down_key, cx) && input(cx).keyboard.as_deref() != Some(down_key.as_str()) {
            release_keyboard(cx);
            window.blur(cx);
            input(cx).keyboard = Some(down_key.clone());
            with_native(&down_key, cx, |native| native.set_focused(true));
        }
        let (x, y) = local(event.position, bounds);
        with_native(&down_key, cx, |native| {
            native.pointer(PointerInput {
                action: PointerAction::Down,
                x,
                y,
                pressed: true,
                modifiers: event.modifiers,
            });
        });
        cx.stop_propagation();
    });

    let up_key = key.to_owned();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _window, cx| {
        if phase != DispatchPhase::Bubble
            || event.button != MouseButton::Left
            || input(cx).pressed.as_deref() != Some(up_key.as_str())
        {
            return;
        }
        input(cx).pressed = None;
        let (x, y) = local(event.position, bounds);
        with_native(&up_key, cx, |native| {
            native.pointer(PointerInput {
                action: PointerAction::Up,
                x,
                y,
                pressed: true,
                modifiers: event.modifiers,
            });
        });
        cx.stop_propagation();
    });

    let move_key = key.to_owned();
    let move_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let pressed = input(cx).pressed.as_deref() == Some(move_key.as_str());
        let was_hovered = input(cx).hovered.as_deref() == Some(move_key.as_str());
        let hovered = move_hitbox.is_hovered(window);
        if !hovered && !pressed && !was_hovered {
            return;
        }
        let action = if hovered || pressed {
            PointerAction::Move
        } else {
            PointerAction::Leave
        };
        if hovered {
            input(cx).hovered = Some(move_key.clone());
        } else if was_hovered {
            input(cx).hovered = None;
        }
        let (x, y) = local(event.position, bounds);
        with_native(&move_key, cx, |native| {
            native.pointer(PointerInput {
                action,
                x,
                y,
                pressed,
                modifiers: event.modifiers,
            });
        });
    });

    let scroll_key = key.to_owned();
    let scroll_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.modifiers.control
            || !scroll_hitbox.should_handle_scroll(window)
            || !can_scroll(&scroll_key, cx)
        {
            return;
        }
        let delta = event.delta.pixel_delta(SCROLL_LINE_HEIGHT);
        let (x, y) = local(event.position, bounds);
        with_native(&scroll_key, cx, |native| {
            native.pointer(PointerInput {
                action: PointerAction::Scroll {
                    delta_x: f32::from(delta.x),
                    delta_y: f32::from(delta.y),
                },
                x,
                y,
                pressed: false,
                modifiers: event.modifiers,
            });
        });
        cx.stop_propagation();
    });
}
