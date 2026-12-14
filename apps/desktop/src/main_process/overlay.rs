use std::collections::HashSet;
use std::time::Duration;

use gpui::{
    App, AppContext, BorrowAppContext, DisplayId, Global, Task, WeakEntity,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};
use gpui_tokio::Tokio;
use mutualzz_client::keyboard_shortcuts::{ShortcutId, current_platform, global_accelerator};
use mutualzz_client::{RestClient, generate_snowflake};

use crate::main_process::{global_shortcuts, windows};
use crate::overlay::OverlayView;
use crate::overlay::types::{
    OverlayAction, OverlayChatSnapshot, OverlayToast, OverlayVoiceSnapshot,
};
use crate::routes::authenticated::ChatView;
use crate::stores::app_store::AppStore;

const FOREGROUND_POLL_INTERVAL: Duration = Duration::from_millis(1000);
const TOAST_DURATION: Duration = Duration::from_millis(5000);
pub const TOAST_EXIT_DURATION: Duration = Duration::from_millis(250);
const MAX_TOASTS: usize = 3;
const MAX_MESSAGE_LENGTH: usize = 2000;
const TEST_ENVIRONMENT_VARIABLE: &str = "MZ_OVERLAY_TEST";

#[derive(Default)]
pub struct GameOverlay {
    window: Option<WindowHandle<OverlayView>>,
    display_id: Option<DisplayId>,
    visible: bool,
    interactive: bool,
    test_mode: bool,
    game_process_ids: HashSet<u32>,
    game_window: Option<isize>,
    overlay_window: Option<isize>,
    foreground_task: Option<Task<()>>,
    voice: OverlayVoiceSnapshot,
    toasts: Vec<OverlayToast>,
    chat_snapshot: OverlayChatSnapshot,
    chat: Option<WeakEntity<ChatView>>,
    rest: Option<RestClient>,
}

impl Global for GameOverlay {}

pub fn is_supported() -> bool {
    cfg!(windows) || cfg!(debug_assertions)
}

pub fn is_enabled(cx: &App) -> bool {
    is_supported() && cx.global::<AppStore>().overlay_settings.enabled
}

pub fn install(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    overlay.chat = Some(chat);
    overlay.rest = Some(rest);
    let wants_test_mode = std::env::var(TEST_ENVIRONMENT_VARIABLE).as_deref() == Ok("1");
    if wants_test_mode && !overlay.test_mode {
        overlay.test_mode = true;
        show(None, cx);
    }
}

pub fn rest(cx: &App) -> Option<RestClient> {
    cx.try_global::<GameOverlay>()
        .and_then(|overlay| overlay.rest.clone())
}

pub fn voice(cx: &App) -> OverlayVoiceSnapshot {
    cx.try_global::<GameOverlay>()
        .map(|overlay| overlay.voice.clone())
        .unwrap_or_default()
}

pub fn toasts(cx: &App) -> Vec<OverlayToast> {
    cx.try_global::<GameOverlay>()
        .map(|overlay| overlay.toasts.clone())
        .unwrap_or_default()
}

pub fn chat_snapshot(cx: &App) -> OverlayChatSnapshot {
    cx.try_global::<GameOverlay>()
        .map(|overlay| overlay.chat_snapshot.clone())
        .unwrap_or_default()
}

pub fn set_chat_snapshot(snapshot: OverlayChatSnapshot, cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    if overlay.chat_snapshot.same_view(&snapshot) {
        return;
    }
    overlay.chat_snapshot = snapshot;
    notify_view(cx);
}

pub fn is_interactive(cx: &App) -> bool {
    cx.try_global::<GameOverlay>()
        .is_some_and(|overlay| overlay.interactive)
}

fn notify_view(cx: &mut App) {
    let Some(window) = cx
        .try_global::<GameOverlay>()
        .and_then(|overlay| overlay.window)
    else {
        return;
    };
    let _ = window.update(cx, |_view, _window, cx| cx.notify());
}

pub fn set_voice(snapshot: OverlayVoiceSnapshot, cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    if overlay.voice == snapshot {
        return;
    }
    overlay.voice = snapshot;
    notify_view(cx);
}

pub fn push_toast(toast: OverlayToast, cx: &mut App) {
    if !is_enabled(cx) {
        return;
    }
    let toast_id = toast.id.clone();
    let overlay = cx.default_global::<GameOverlay>();
    overlay.toasts.push(toast);
    let excess = overlay.toasts.len().saturating_sub(MAX_TOASTS);
    overlay.toasts.drain(..excess);
    notify_view(cx);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(TOAST_DURATION - TOAST_EXIT_DURATION)
            .await;
        cx.update(|cx| {
            let overlay = cx.default_global::<GameOverlay>();
            for existing in &mut overlay.toasts {
                if existing.id == toast_id {
                    existing.leaving = true;
                }
            }
            notify_view(cx);
        });
        cx.background_executor().timer(TOAST_EXIT_DURATION).await;
        cx.update(|cx| {
            cx.default_global::<GameOverlay>()
                .toasts
                .retain(|existing| existing.id != toast_id);
            notify_view(cx);
        });
    })
    .detach();
}

pub fn set_game_process_ids(process_ids: HashSet<u32>, cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    if overlay.game_process_ids == process_ids {
        return;
    }
    overlay.game_process_ids = process_ids;
    update_foreground_watcher(cx);
}

pub fn sync_settings(cx: &mut App) {
    if !is_enabled(cx) {
        close_window(cx);
    } else if cx.global::<GameOverlay>().visible {
        register_hotkey(cx);
    }
    update_foreground_watcher(cx);
    notify_view(cx);
}

pub fn reset_positions(cx: &mut App) {
    cx.update_global::<AppStore, _>(|store, _cx| store.reset_overlay_widgets());
    let Some(window) = cx
        .try_global::<GameOverlay>()
        .and_then(|overlay| overlay.window)
    else {
        return;
    };
    let _ = window.update(cx, |view, _window, cx| view.reset_positions(cx));
}

fn register_hotkey(cx: &mut App) {
    let accelerator = global_accelerator(
        &cx.global::<AppStore>().overlay_settings.hotkey,
        current_platform(),
    );
    if !global_shortcuts::set_overlay_hotkey(accelerator.as_deref(), cx) {
        eprintln!("Overlay hotkey {accelerator:?} could not be registered");
    }
}

fn unregister_hotkey(cx: &mut App) {
    global_shortcuts::set_overlay_hotkey(None, cx);
}

fn open_window(display_id: Option<DisplayId>, cx: &mut App) -> bool {
    let display = display_id
        .and_then(|display_id| cx.find_display(display_id))
        .or_else(|| cx.primary_display());
    let Some(display) = display else {
        return false;
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(display.bounds())),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: Some(display.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    };
    let mut overlay_window = None;
    let opened = cx.open_window(options, |window, cx| {
        window.set_input_region(Some(&[]));
        native::set_focusable(window, false);
        overlay_window = native::window_id(window);
        cx.new(OverlayView::new)
    });
    match opened {
        Ok(handle) => {
            let overlay = cx.default_global::<GameOverlay>();
            overlay.window = Some(handle);
            overlay.overlay_window = overlay_window;
            overlay.display_id = Some(display.id());
            true
        }
        Err(error) => {
            eprintln!("failed to open the game overlay: {error:#}");
            false
        }
    }
}

fn close_window(cx: &mut App) {
    unregister_hotkey(cx);
    let overlay = cx.default_global::<GameOverlay>();
    overlay.visible = false;
    overlay.interactive = false;
    overlay.display_id = None;
    overlay.overlay_window = None;
    if let Some(window) = overlay.window.take() {
        let _ = window.update(cx, |_view, window, _cx| window.remove_window());
    }
}

fn show(display_id: Option<DisplayId>, cx: &mut App) {
    if !is_enabled(cx) {
        return;
    }
    let overlay = cx.global::<GameOverlay>();
    let moved_display = display_id.is_some() && overlay.display_id != display_id;
    if overlay.window.is_some() && moved_display {
        close_window(cx);
    }
    if cx.global::<GameOverlay>().window.is_none() && !open_window(display_id, cx) {
        return;
    }
    let overlay = cx.default_global::<GameOverlay>();
    if overlay.visible {
        return;
    }
    overlay.visible = true;
    let window = overlay.window;
    register_hotkey(cx);
    if let Some(window) = window {
        let _ = window.update(cx, |_view, window, _cx| native::show_without_focus(window));
    }
}

fn hide(cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    if !overlay.visible {
        return;
    }
    if overlay.interactive {
        apply_interactive(false, false, cx);
    }
    let overlay = cx.default_global::<GameOverlay>();
    overlay.visible = false;
    let window = overlay.window;
    unregister_hotkey(cx);
    if let Some(window) = window {
        let _ = window.update(cx, |_view, window, _cx| native::hide(window));
    }
}

fn apply_interactive(value: bool, return_focus_to_game: bool, cx: &mut App) {
    let overlay = cx.default_global::<GameOverlay>();
    let Some(window) = overlay.window else {
        return;
    };
    if value && !overlay.visible {
        return;
    }
    overlay.interactive = value;
    let game_window = overlay.game_window;
    let _ = window.update(cx, |view, window, cx| {
        if value {
            window.set_input_region(None);
            native::set_focusable(window, true);
            native::bring_forward(window);
            view.focus(window, cx);
        } else {
            window.set_input_region(Some(&[]));
            native::set_focusable(window, false);
        }
        cx.notify();
    });
    if !value
        && return_focus_to_game
        && let Some(game_window) = game_window
    {
        native::focus_window(game_window);
    }
}

pub fn toggle_interactive(cx: &mut App) {
    let interactive = is_interactive(cx);
    apply_interactive(!interactive, true, cx);
}

pub fn leave_interactive(cx: &mut App) {
    apply_interactive(false, true, cx);
}

fn update_foreground_watcher(cx: &mut App) {
    let enabled = is_enabled(cx);
    let overlay = cx.default_global::<GameOverlay>();
    let should_watch =
        cfg!(windows) && enabled && !overlay.game_process_ids.is_empty() && !overlay.test_mode;
    if should_watch {
        let needs_task = overlay.foreground_task.is_none();
        if needs_task {
            let task = cx.spawn(async move |cx| {
                loop {
                    cx.update(check_foreground_window);
                    cx.background_executor()
                        .timer(FOREGROUND_POLL_INTERVAL)
                        .await;
                }
            });
            cx.default_global::<GameOverlay>().foreground_task = Some(task);
        }
        return;
    }
    overlay.foreground_task = None;
    if !overlay.test_mode {
        close_window(cx);
    }
}

fn check_foreground_window(cx: &mut App) {
    if is_interactive(cx) {
        return;
    }
    let Some(foreground) = native::foreground_window() else {
        hide(cx);
        return;
    };
    let overlay = cx.default_global::<GameOverlay>();
    if overlay.overlay_window == Some(foreground.window) {
        if let Some(game_window) = overlay.game_window {
            native::focus_window(game_window);
        }
        return;
    }
    if !overlay.game_process_ids.contains(&foreground.process_id) {
        hide(cx);
        return;
    }
    overlay.game_window = Some(foreground.window);
    show(Some(DisplayId::new(foreground.monitor)), cx);
}

pub fn run_action(action: OverlayAction, cx: &mut App) {
    if let OverlayAction::SendMessage {
        channel_id,
        content,
    } = action
    {
        send_message(channel_id, content, cx);
        return;
    }
    let Some(chat) = cx
        .try_global::<GameOverlay>()
        .and_then(|overlay| overlay.chat.clone())
    else {
        return;
    };
    let shortcut = match action {
        OverlayAction::ToggleMute => ShortcutId::ToggleMute,
        OverlayAction::ToggleDeafen => ShortcutId::ToggleDeafen,
        OverlayAction::Disconnect => ShortcutId::DisconnectVoice,
        OverlayAction::OpenMessage {
            channel_id,
            message_id,
        } => {
            apply_interactive(false, false, cx);
            windows::with_main_window(cx, move |window, cx| {
                windows::show_window(window);
                let _ = chat.update(cx, |chat, cx| {
                    chat.jump_to_message(&channel_id, Some(message_id), window, cx);
                });
            });
            return;
        }
        OverlayAction::Close => {
            apply_interactive(false, true, cx);
            return;
        }
        OverlayAction::OpenApp => {
            apply_interactive(false, false, cx);
            windows::with_main_window(cx, |window, _cx| windows::show_window(window));
            return;
        }
        OverlayAction::SendMessage { .. } => return,
    };
    let _ = chat.update(cx, |chat, cx| chat.run_voice_shortcut(shortcut, cx));
}

fn send_message(channel_id: String, content: String, cx: &mut App) {
    let content = content.trim().to_string();
    if content.is_empty() || content.chars().count() >= MAX_MESSAGE_LENGTH {
        return;
    }
    let Some(rest) = rest(cx) else {
        return;
    };
    let nonce = generate_snowflake();
    Tokio::spawn_result(cx, async move {
        rest.send_message_reply(&channel_id, &content, &nonce, None, false, &[])
            .await
    })
    .detach();
}

#[cfg(windows)]
mod native {
    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, SW_HIDE,
        SW_SHOWNOACTIVATE, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, WS_EX_NOACTIVATE,
    };

    pub struct ForegroundWindow {
        pub process_id: u32,
        pub window: isize,
        pub monitor: u64,
    }

    fn native_window(window: &Window) -> Option<HWND> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as _)),
            _ => None,
        }
    }

    pub fn foreground_window() -> Option<ForegroundWindow> {
        unsafe {
            let window = GetForegroundWindow();
            if window.is_invalid() {
                return None;
            }
            let mut process_id = 0u32;
            if GetWindowThreadProcessId(window, Some(&mut process_id as *mut u32)) == 0 {
                return None;
            }
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            Some(ForegroundWindow {
                process_id,
                window: window.0 as isize,
                monitor: monitor.0 as u64,
            })
        }
    }

    pub fn show_without_focus(window: &Window) {
        if let Some(handle) = native_window(window) {
            unsafe {
                let _ = ShowWindow(handle, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn hide(window: &Window) {
        if let Some(handle) = native_window(window) {
            unsafe {
                let _ = ShowWindow(handle, SW_HIDE);
            }
        }
    }

    pub fn window_id(window: &Window) -> Option<isize> {
        native_window(window).map(|handle| handle.0 as isize)
    }

    pub fn set_focusable(window: &Window, focusable: bool) {
        let Some(handle) = native_window(window) else {
            return;
        };
        unsafe {
            let current_style = GetWindowLongPtrW(handle, GWL_EXSTYLE);
            let no_activate = WS_EX_NOACTIVATE.0 as isize;
            let next_style = if focusable {
                current_style & !no_activate
            } else {
                current_style | no_activate
            };
            if next_style != current_style {
                SetWindowLongPtrW(handle, GWL_EXSTYLE, next_style);
            }
        }
    }

    pub fn bring_forward(window: &Window) {
        if let Some(handle) = native_window(window) {
            unsafe {
                let _ = SetForegroundWindow(handle);
                let _ = SetFocus(Some(handle));
            }
        }
    }

    pub fn focus_window(window: isize) {
        unsafe {
            let _ = SetForegroundWindow(HWND(window as _));
        }
    }
}

#[cfg(not(windows))]
mod native {
    use gpui::Window;

    pub struct ForegroundWindow {
        pub process_id: u32,
        pub window: isize,
        pub monitor: u64,
    }

    pub fn foreground_window() -> Option<ForegroundWindow> {
        None
    }

    pub fn show_without_focus(_window: &Window) {}

    pub fn hide(_window: &Window) {}

    pub fn window_id(_window: &Window) -> Option<isize> {
        None
    }

    pub fn set_focusable(_window: &Window, _focusable: bool) {}

    pub fn bring_forward(_window: &Window) {}

    pub fn focus_window(_window: isize) {}
}
