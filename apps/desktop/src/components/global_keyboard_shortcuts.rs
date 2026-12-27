use gpui::{App, BorrowAppContext, Global, Keystroke, Subscription, WeakEntity};
use mutualzz_client::keyboard_shortcuts::{
    KeyPress, ShortcutId, chord_from_key_press, current_platform, find_keyboard_shortcut_conflict,
    matches_key_press, merge_keyboard_shortcuts, physical_key_press,
};

use crate::routes::authenticated::ChatView;
use crate::stores::app_store::AppStore;

const TEXT_INPUT_CONTEXT: &str = "TextInput";

#[derive(Default)]
pub struct KeybindRecorder {
    pub recording: Option<ShortcutId>,
    pub conflict: Option<(ShortcutId, ShortcutId)>,
    pub recording_overlay: bool,
}

impl Global for KeybindRecorder {}

pub fn start_recording(id: ShortcutId, cx: &mut App) {
    let recorder = cx.default_global::<KeybindRecorder>();
    recorder.recording = Some(id);
    recorder.recording_overlay = false;
    recorder.conflict = None;
    cx.refresh_windows();
}

pub fn start_overlay_recording(cx: &mut App) {
    let recorder = cx.default_global::<KeybindRecorder>();
    recorder.recording = None;
    recorder.recording_overlay = true;
    recorder.conflict = None;
    cx.refresh_windows();
}

pub fn cancel_recording(cx: &mut App) {
    let recorder = cx.default_global::<KeybindRecorder>();
    recorder.recording = None;
    recorder.recording_overlay = false;
    recorder.conflict = None;
    cx.refresh_windows();
}

pub fn is_recording(cx: &App) -> bool {
    cx.try_global::<KeybindRecorder>()
        .is_some_and(|recorder| recorder.recording.is_some() || recorder.recording_overlay)
}

fn shifted_symbol(keystroke: &Keystroke, shift_held: bool) -> Option<String> {
    let produced = keystroke.key_char.as_ref()?;
    let mut characters = produced.chars();
    let character = characters.next()?;
    (shift_held
        && characters.next().is_none()
        && !character.is_alphanumeric()
        && !character.is_whitespace())
    .then(|| produced.clone())
}

fn key_press(keystroke: &Keystroke, shift_held: bool) -> KeyPress {
    let shift_held = shift_held || keystroke.modifiers.shift;
    KeyPress {
        key: shifted_symbol(keystroke, shift_held).unwrap_or_else(|| keystroke.key.clone()),
        ctrl: keystroke.modifiers.control,
        shift: shift_held,
        alt: keystroke.modifiers.alt,
        meta: keystroke.modifiers.platform,
    }
}

fn save_overlay_hotkey(hotkey: String, cx: &mut App) {
    cx.update_global::<AppStore, _>(|store, _cx| {
        store.update_overlay_settings(|settings| settings.hotkey = hotkey)
    });
    cancel_recording(cx);
    crate::main_process::overlay::sync_settings(cx);
}

fn record_overlay(press: &KeyPress, cx: &mut App) -> bool {
    if !cx.default_global::<KeybindRecorder>().recording_overlay {
        return false;
    }
    let no_modifiers = !press.ctrl && !press.shift && !press.alt && !press.meta;
    if press.key == "escape" {
        cancel_recording(cx);
        return true;
    }
    if no_modifiers && (press.key == "backspace" || press.key == "delete") {
        save_overlay_hotkey(String::new(), cx);
        return true;
    }
    if let Some(hotkey) = chord_from_key_press(press, current_platform()) {
        save_overlay_hotkey(hotkey, cx);
    }
    true
}

fn record(press: &KeyPress, cx: &mut App) -> bool {
    if record_overlay(press, cx) {
        return true;
    }
    let Some(id) = cx.default_global::<KeybindRecorder>().recording else {
        return false;
    };
    let no_modifiers = !press.ctrl && !press.shift && !press.alt && !press.meta;
    if press.key == "escape" {
        cancel_recording(cx);
        return true;
    }
    if no_modifiers && (press.key == "backspace" || press.key == "delete") {
        cx.update_global::<AppStore, _>(|store, _cx| store.set_keyboard_shortcut(id, ""));
        cancel_recording(cx);
        return true;
    }
    let platform = current_platform();
    let Some(hotkey) = chord_from_key_press(press, platform) else {
        return true;
    };
    let conflict = find_keyboard_shortcut_conflict(
        id,
        &hotkey,
        &cx.global::<AppStore>().keyboard_shortcuts,
        platform,
    );
    if conflict.is_none() {
        cx.update_global::<AppStore, _>(|store, _cx| store.set_keyboard_shortcut(id, &hotkey));
    }
    let recorder = cx.default_global::<KeybindRecorder>();
    recorder.recording = None;
    recorder.conflict = conflict.map(|other| (id, other));
    cx.refresh_windows();
    true
}

pub fn install(chat: WeakEntity<ChatView>, cx: &mut App) -> Subscription {
    cx.intercept_keystrokes(move |event, window, cx| {
        let press = key_press(&event.keystroke, window.modifiers().shift);
        let base_press = KeyPress {
            key: event.keystroke.key.clone(),
            shift: event.keystroke.modifiers.shift,
            ..press.clone()
        };
        let physical_press = physical_key_press(&press, event.code);
        if record(physical_press.as_ref().unwrap_or(&press), cx) {
            cx.stop_propagation();
            return;
        }
        let in_input = event
            .context_stack
            .iter()
            .any(|context| context.contains(TEXT_INPUT_CONTEXT));
        let platform = current_platform();
        let shortcuts = merge_keyboard_shortcuts(&cx.global::<AppStore>().keyboard_shortcuts);
        let matched = shortcuts.into_iter().find(|(id, hotkey)| {
            !hotkey.trim().is_empty()
                && !crate::main_process::global_shortcuts::is_handled_globally(*id, cx)
                && !(id.ignores_inputs() && in_input)
                && (matches_key_press(&press, hotkey, platform)
                    || matches_key_press(&base_press, hotkey, platform)
                    || physical_press
                        .as_ref()
                        .is_some_and(|physical| matches_key_press(physical, hotkey, platform)))
        });
        let Some((id, _hotkey)) = matched else {
            return;
        };
        cx.stop_propagation();
        let _ = chat.update(cx, |chat, cx| chat.run_shortcut(id, window, cx));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keystroke(key: &str, key_char: Option<&str>, shift: bool) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers {
                shift,
                ..gpui::Modifiers::default()
            },
            key: key.to_owned(),
            key_char: key_char.map(str::to_owned),
        }
    }

    #[test]
    fn shifted_symbols_record_like_event_key() {
        assert_eq!(key_press(&keystroke("1", Some("!"), true), true).key, "!");
        assert_eq!(key_press(&keystroke("/", Some("?"), true), true).key, "?");
        assert_eq!(key_press(&keystroke("a", Some("A"), true), true).key, "a");
        assert_eq!(key_press(&keystroke("1", Some("1"), false), false).key, "1");
        assert_eq!(
            key_press(&keystroke("space", Some(" "), true), true).key,
            "space"
        );
        assert_eq!(key_press(&keystroke("1", None, true), true).key, "1");
        let windows_shifted = key_press(&keystroke("!", Some("!"), false), true);
        assert_eq!(windows_shifted.key, "!");
        assert!(windows_shifted.shift);
    }
}
