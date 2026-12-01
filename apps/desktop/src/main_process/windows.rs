use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyWindowHandle, App, Global, Subscription, Window};

pub type UnloadGuard = Rc<dyn Fn(&App) -> bool>;

#[derive(Default)]
struct MainWindowState {
    handle: Option<AnyWindowHandle>,
    quitting: Cell<bool>,
    unload_guard: Option<UnloadGuard>,
    hidden: Cell<bool>,
    _visibility: Option<Subscription>,
}

fn unload_blocked(cx: &App) -> bool {
    cx.global::<MainWindowState>()
        .unload_guard
        .as_ref()
        .is_some_and(|guard| guard(cx))
}

pub fn set_unload_guard(guard: Option<UnloadGuard>, cx: &mut App) {
    cx.global_mut::<MainWindowState>().unload_guard = guard;
}

impl Global for MainWindowState {}

pub fn init(cx: &mut App) {
    cx.set_global(MainWindowState::default());
}

pub fn register_main_window(window: &mut Window, cx: &mut App) {
    let visibility = window.observe_window_visibility(|visibility, window, cx| {
        let hidden = !visibility.is_visible();
        let was_hidden = cx.global::<MainWindowState>().hidden.replace(hidden);
        if was_hidden && !hidden {
            refetch_on_window_focus(window);
        }
    });
    let state = cx.global_mut::<MainWindowState>();
    state.handle = Some(window.window_handle());
    state.hidden.set(!window.is_visible());
    state._visibility = Some(visibility);
    window.on_window_should_close(cx, |window, cx| {
        if cx.global::<MainWindowState>().quitting.get() {
            return !unload_blocked(cx);
        }
        hide_window(window);
        false
    });
}

fn refetch_on_window_focus(window: &mut Window) {
    let shown_at = Instant::now();
    window.refresh();
    window.on_next_frame(move |window, _cx| {
        window.on_next_frame(move |_window, cx| {
            crate::stores::query_client::refetch_stale_used_since(shown_at, cx);
        });
    });
}

pub fn is_main_window_hidden(cx: &App) -> bool {
    is_hidden_to_tray()
        || cx
            .try_global::<MainWindowState>()
            .is_some_and(|state| state.hidden.get())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn app_id() -> Option<String> {
    Some(crate::main_process::session_bus::APP_ID.to_owned())
}

#[cfg(any(windows, target_os = "macos"))]
pub fn app_id() -> Option<String> {
    None
}

pub fn set_quitting(quitting: bool, cx: &App) {
    cx.global::<MainWindowState>().quitting.set(quitting);
}

pub fn quit(cx: &mut App) {
    set_quitting(true, cx);
    if unload_blocked(cx) {
        return;
    }
    cx.quit();
}

fn with_main_window(cx: &mut App, action: impl FnOnce(&mut Window, &mut App)) {
    let Some(handle) = cx.global::<MainWindowState>().handle else {
        return;
    };
    let _ = handle.update(cx, |_root, window, cx| action(window, cx));
}

pub fn focus_main_window(cx: &mut App) {
    with_main_window(cx, |window, _cx| show_window(window));
}

pub fn toggle_main_window(cx: &mut App) {
    with_main_window(cx, |window, _cx| {
        if is_window_visible(window) {
            hide_window(window);
        } else {
            show_window(window);
        }
    });
}

#[cfg(windows)]
fn native_window(window: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as _),
        _ => None,
    }
}

#[cfg(windows)]
fn hide_window(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    if let Some(hwnd) = native_window(window) {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

#[cfg(windows)]
pub fn show_window(window: &mut Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let Some(hwnd) = native_window(window) else {
        window.activate_window();
        return;
    };
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
    }
}

#[cfg(windows)]
fn is_window_visible(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    native_window(window).is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) } != 0)
}

#[cfg(not(any(windows, target_os = "macos")))]
static HIDDEN_TO_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(any(windows, target_os = "macos")))]
fn is_hidden_to_tray() -> bool {
    HIDDEN_TO_TRAY.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(any(windows, target_os = "macos"))]
fn is_hidden_to_tray() -> bool {
    false
}

#[cfg(not(any(windows, target_os = "macos")))]
fn hide_window(window: &Window) {
    HIDDEN_TO_TRAY.store(true, std::sync::atomic::Ordering::Relaxed);
    window.hide_window();
}

#[cfg(target_os = "macos")]
fn native_view(window: &Window) -> Option<std::ptr::NonNull<std::ffi::c_void>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(handle) => Some(handle.ns_view),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn hide_window(window: &Window) {
    if let Some(view) = native_view(window) {
        crate::main_process::macos::hide_window(view);
    }
}

pub fn show_window_with_token(activation_token: Option<String>, window: &mut Window) {
    match activation_token {
        Some(token) if !is_hidden_to_tray() => window.activate_window_with_token(token),
        _ => show_window(window),
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn show_window(window: &mut Window) {
    if HIDDEN_TO_TRAY.swap(false, std::sync::atomic::Ordering::Relaxed) {
        refetch_on_window_focus(window);
    }
    window.show_window();
}

#[cfg(target_os = "macos")]
pub fn show_window(window: &mut Window) {
    window.activate_window();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_window_visible(_window: &Window) -> bool {
    !is_hidden_to_tray()
}

#[cfg(target_os = "macos")]
fn is_window_visible(window: &Window) -> bool {
    native_view(window).is_some_and(crate::main_process::macos::is_window_visible)
}

#[cfg(windows)]
thread_local! {
    static WINDOW_ICONS: std::cell::RefCell<Vec<windows::Win32::UI::WindowsAndMessaging::HICON>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(windows)]
pub fn set_window_icon(icon: &image::RgbaImage, window: &Window) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetSystemMetrics, ICON_BIG, ICON_SMALL, SM_CXICON, SM_CXSMICON, SendMessageW,
        WM_SETICON,
    };

    let Some(hwnd) = native_window(window) else {
        return;
    };
    let hwnd = HWND(hwnd as _);
    let scale = window.scale_factor();
    let created: Vec<_> = [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)]
        .into_iter()
        .filter_map(|(kind, metric)| {
            let size = ((unsafe { GetSystemMetrics(metric) } as f32) * scale).round() as u32;
            let resized = crate::utils::icons::resized(icon, size.max(1));
            let handle =
                unsafe { crate::main_process::native_icon::create_icon(resized.as_raw(), size) }?;
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(handle.0 as isize)),
                );
            }
            Some(handle)
        })
        .collect();
    WINDOW_ICONS.with(|icons| {
        for previous in icons.replace(created) {
            unsafe {
                let _ = DestroyIcon(previous);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn set_window_icon(_icon: &image::RgbaImage, _window: &Window) {}
