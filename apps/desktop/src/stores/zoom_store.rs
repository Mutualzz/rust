use gpui::{App, DispatchPhase, Global, Keystroke, ScrollDelta, ScrollEvent, Window};
use serde::{Deserialize, Serialize};

use crate::stores::persisted;

pub const STORE_FILE: &str = "zoom.json";
const ZOOM_STEP: f32 = 0.5;
const MIN_ZOOM_LEVEL: f32 = -3.0;
const MAX_ZOOM_LEVEL: f32 = 5.0;
const ZOOM_LEVEL_BASE: f32 = 1.2;
const WHEEL_STEP_DISTANCE: f32 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomAction {
    In,
    Out,
    Reset,
}

#[derive(Default, Serialize, Deserialize)]
struct SavedZoom {
    level: f32,
}

#[derive(Default)]
struct ZoomStore {
    level: f32,
    wheel_travel: f32,
}

impl Global for ZoomStore {}

fn clamp_zoom_level(level: f32) -> f32 {
    if level.is_finite() {
        level.clamp(MIN_ZOOM_LEVEL, MAX_ZOOM_LEVEL)
    } else {
        0.0
    }
}

pub fn zoom_factor(level: f32) -> f32 {
    ZOOM_LEVEL_BASE.powf(level)
}

pub fn next_zoom_level(level: f32, action: ZoomAction) -> f32 {
    match action {
        ZoomAction::Reset => 0.0,
        ZoomAction::In => clamp_zoom_level(level + ZOOM_STEP),
        ZoomAction::Out => clamp_zoom_level(level - ZOOM_STEP),
    }
}

pub fn zoom_action(keystroke: &Keystroke) -> Option<ZoomAction> {
    let modifiers = keystroke.modifiers;
    if !(modifiers.control || modifiers.platform) || modifiers.alt {
        return None;
    }
    match keystroke.key.as_str() {
        "+" | "=" => Some(ZoomAction::In),
        "-" => Some(ZoomAction::Out),
        "0" => Some(ZoomAction::Reset),
        _ => None,
    }
}

fn wheel_actions(vertical_delta: f32, travel: &mut f32) -> Vec<ZoomAction> {
    *travel += vertical_delta;
    let mut actions = Vec::new();
    while *travel >= WHEEL_STEP_DISTANCE {
        actions.push(ZoomAction::In);
        *travel -= WHEEL_STEP_DISTANCE;
    }
    while *travel <= -WHEEL_STEP_DISTANCE {
        actions.push(ZoomAction::Out);
        *travel += WHEEL_STEP_DISTANCE;
    }
    actions
}

pub fn init(cx: &mut App) {
    let saved: SavedZoom = persisted::load(STORE_FILE);
    cx.set_global(ZoomStore {
        level: clamp_zoom_level(saved.level),
        wheel_travel: 0.0,
    });
    cx.intercept_keystrokes(|event, window, cx| {
        if let Some(action) = zoom_action(&event.keystroke) {
            apply_action(action, window, cx);
            cx.stop_propagation();
        }
    })
    .detach();
}

pub fn apply_saved(window: &mut Window, cx: &App) {
    window.set_zoom(zoom_factor(cx.global::<ZoomStore>().level));
}

pub fn apply_action(action: ZoomAction, window: &mut Window, cx: &mut App) {
    let store = cx.global_mut::<ZoomStore>();
    store.level = next_zoom_level(store.level, action);
    let level = store.level;
    persisted::save(STORE_FILE, &SavedZoom { level });
    window.set_zoom(zoom_factor(level));
}

pub fn listen_for_wheel(window: &mut Window) {
    window.on_mouse_event(|event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture || !(event.modifiers.control || event.modifiers.platform)
        {
            return;
        }
        cx.stop_propagation();
        let vertical = match event.delta {
            ScrollDelta::Lines(delta) => delta.y * WHEEL_STEP_DISTANCE,
            ScrollDelta::Pixels(delta) => f32::from(delta.y),
        };
        let actions = {
            let store = cx.global_mut::<ZoomStore>();
            wheel_actions(vertical, &mut store.wheel_travel)
        };
        for action in actions {
            apply_action(action, window, cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keystroke(key: &str, control: bool, alt: bool) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers {
                control,
                alt,
                ..gpui::Modifiers::default()
            },
            key: key.to_owned(),
            key_char: None,
        }
    }

    #[test]
    fn zoom_levels_step_and_clamp_like_electron() {
        assert_eq!(next_zoom_level(0.0, ZoomAction::In), 0.5);
        assert_eq!(next_zoom_level(5.0, ZoomAction::In), 5.0);
        assert_eq!(next_zoom_level(-3.0, ZoomAction::Out), -3.0);
        assert_eq!(next_zoom_level(2.5, ZoomAction::Reset), 0.0);
        assert_eq!(clamp_zoom_level(9.0), 5.0);
        assert_eq!(clamp_zoom_level(f32::NAN), 0.0);
        assert!((zoom_factor(1.0) - 1.2).abs() < f32::EPSILON);
        assert_eq!(zoom_factor(0.0), 1.0);
    }

    #[test]
    fn zoom_keys_need_control_without_alt() {
        assert_eq!(
            zoom_action(&keystroke("=", true, false)),
            Some(ZoomAction::In)
        );
        assert_eq!(
            zoom_action(&keystroke("+", true, false)),
            Some(ZoomAction::In)
        );
        assert_eq!(
            zoom_action(&keystroke("-", true, false)),
            Some(ZoomAction::Out)
        );
        assert_eq!(
            zoom_action(&keystroke("0", true, false)),
            Some(ZoomAction::Reset)
        );
        assert_eq!(zoom_action(&keystroke("=", false, false)), None);
        assert_eq!(zoom_action(&keystroke("=", true, true)), None);
        assert_eq!(zoom_action(&keystroke("1", true, false)), None);
    }

    #[test]
    fn wheel_steps_once_per_notch() {
        let mut travel = 0.0;
        assert_eq!(wheel_actions(50.0, &mut travel), vec![ZoomAction::In]);
        assert_eq!(wheel_actions(-30.0, &mut travel), Vec::<ZoomAction>::new());
        assert_eq!(wheel_actions(-30.0, &mut travel), vec![ZoomAction::Out]);
    }
}
