use std::rc::Rc;
use std::time::Duration;

use gpui::{App, Global, Task};

use crate::main_process::windows;

const POLL_INTERVAL: Duration = Duration::from_millis(15);

pub type PushToTalkHandler = Rc<dyn Fn(bool, &mut App)>;

#[derive(Default)]
struct GlobalPushToTalk {
    watched_code: Option<String>,
    reported_pressed: bool,
    handler: Option<PushToTalkHandler>,
    poll_task: Option<Task<()>>,
}

impl Global for GlobalPushToTalk {}

fn report(pressed: bool, cx: &mut App) {
    let state = cx.default_global::<GlobalPushToTalk>();
    if state.reported_pressed == pressed {
        return;
    }
    state.reported_pressed = pressed;
    if let Some(handler) = state.handler.clone() {
        handler(pressed, cx);
    }
}

fn stop(cx: &mut App) {
    let state = cx.default_global::<GlobalPushToTalk>();
    state.poll_task = None;
    state.watched_code = None;
    report(false, cx);
}

pub fn watch(code: Option<String>, handler: PushToTalkHandler, cx: &mut App) {
    let code = code.filter(|code| cfg!(windows) && !code.is_empty());
    if cx.default_global::<GlobalPushToTalk>().watched_code == code {
        return;
    }
    stop(cx);
    let Some(code) = code else {
        return;
    };
    let Some(virtual_key) = native::virtual_key(&code) else {
        return;
    };
    let poll_task = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(POLL_INTERVAL).await;
            cx.update(|cx| {
                let pressed =
                    !windows::is_main_window_active(cx) && native::is_key_down(virtual_key);
                report(pressed, cx);
            });
        }
    });
    let state = cx.default_global::<GlobalPushToTalk>();
    state.watched_code = Some(code);
    state.handler = Some(handler);
    state.poll_task = Some(poll_task);
}

pub fn stop_watching(cx: &mut App) {
    stop(cx);
}

#[cfg(windows)]
mod native {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW,
    };

    const KEY_DOWN_BIT: u16 = 0x8000;

    fn fixed_virtual_key(code: &str) -> Option<u32> {
        let virtual_key = match code {
            "Numpad0" => 0x60,
            "Numpad1" => 0x61,
            "Numpad2" => 0x62,
            "Numpad3" => 0x63,
            "Numpad4" => 0x64,
            "Numpad5" => 0x65,
            "Numpad6" => 0x66,
            "Numpad7" => 0x67,
            "Numpad8" => 0x68,
            "Numpad9" => 0x69,
            "NumpadMultiply" => 0x6a,
            "NumpadAdd" => 0x6b,
            "NumpadSubtract" => 0x6d,
            "NumpadDecimal" => 0x6e,
            "NumpadDivide" => 0x6f,
            "NumLock" => 0x90,
            "Pause" => 0x13,
            _ => return None,
        };
        Some(virtual_key)
    }

    fn scan_code(code: &str) -> Option<u32> {
        let scan_code = match code {
            "Escape" => 0x01,
            "Digit1" => 0x02,
            "Digit2" => 0x03,
            "Digit3" => 0x04,
            "Digit4" => 0x05,
            "Digit5" => 0x06,
            "Digit6" => 0x07,
            "Digit7" => 0x08,
            "Digit8" => 0x09,
            "Digit9" => 0x0a,
            "Digit0" => 0x0b,
            "Minus" => 0x0c,
            "Equal" => 0x0d,
            "Backspace" => 0x0e,
            "Tab" => 0x0f,
            "KeyQ" => 0x10,
            "KeyW" => 0x11,
            "KeyE" => 0x12,
            "KeyR" => 0x13,
            "KeyT" => 0x14,
            "KeyY" => 0x15,
            "KeyU" => 0x16,
            "KeyI" => 0x17,
            "KeyO" => 0x18,
            "KeyP" => 0x19,
            "BracketLeft" => 0x1a,
            "BracketRight" => 0x1b,
            "Enter" => 0x1c,
            "ControlLeft" => 0x1d,
            "KeyA" => 0x1e,
            "KeyS" => 0x1f,
            "KeyD" => 0x20,
            "KeyF" => 0x21,
            "KeyG" => 0x22,
            "KeyH" => 0x23,
            "KeyJ" => 0x24,
            "KeyK" => 0x25,
            "KeyL" => 0x26,
            "Semicolon" => 0x27,
            "Quote" => 0x28,
            "Backquote" => 0x29,
            "ShiftLeft" => 0x2a,
            "Backslash" => 0x2b,
            "KeyZ" => 0x2c,
            "KeyX" => 0x2d,
            "KeyC" => 0x2e,
            "KeyV" => 0x2f,
            "KeyB" => 0x30,
            "KeyN" => 0x31,
            "KeyM" => 0x32,
            "Comma" => 0x33,
            "Period" => 0x34,
            "Slash" => 0x35,
            "ShiftRight" => 0x36,
            "AltLeft" => 0x38,
            "Space" => 0x39,
            "CapsLock" => 0x3a,
            "F1" => 0x3b,
            "F2" => 0x3c,
            "F3" => 0x3d,
            "F4" => 0x3e,
            "F5" => 0x3f,
            "F6" => 0x40,
            "F7" => 0x41,
            "F8" => 0x42,
            "F9" => 0x43,
            "F10" => 0x44,
            "ScrollLock" => 0x46,
            "IntlBackslash" => 0x56,
            "F11" => 0x57,
            "F12" => 0x58,
            "F13" => 0x64,
            "F14" => 0x65,
            "F15" => 0x66,
            "F16" => 0x67,
            "F17" => 0x68,
            "F18" => 0x69,
            "F19" => 0x6a,
            "F20" => 0x6b,
            "F21" => 0x6c,
            "F22" => 0x6d,
            "F23" => 0x6e,
            "F24" => 0x76,
            "NumpadEnter" => 0xe01c,
            "ControlRight" => 0xe01d,
            "AltRight" => 0xe038,
            "Home" => 0xe047,
            "ArrowUp" => 0xe048,
            "PageUp" => 0xe049,
            "ArrowLeft" => 0xe04b,
            "ArrowRight" => 0xe04d,
            "End" => 0xe04f,
            "ArrowDown" => 0xe050,
            "PageDown" => 0xe051,
            "Insert" => 0xe052,
            "Delete" => 0xe053,
            "MetaLeft" => 0xe05b,
            "MetaRight" => 0xe05c,
            "ContextMenu" => 0xe05d,
            _ => return None,
        };
        Some(scan_code)
    }

    pub fn virtual_key(code: &str) -> Option<i32> {
        let virtual_key = fixed_virtual_key(code).or_else(|| {
            let scan_code = scan_code(code)?;
            Some(unsafe { MapVirtualKeyW(scan_code, MAPVK_VSC_TO_VK_EX) })
        })?;
        (virtual_key != 0).then_some(virtual_key as i32)
    }

    pub fn is_key_down(virtual_key: i32) -> bool {
        let state = unsafe { GetAsyncKeyState(virtual_key) };
        (state as u16) & KEY_DOWN_BIT != 0
    }
}

#[cfg(not(windows))]
mod native {
    pub fn virtual_key(_code: &str) -> Option<i32> {
        None
    }

    pub fn is_key_down(_virtual_key: i32) -> bool {
        false
    }
}
