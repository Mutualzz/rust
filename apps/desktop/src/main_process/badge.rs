use std::cell::RefCell;

use gpui::{App, Global, Window};

#[cfg(not(any(windows, target_os = "macos")))]
mod launcher;
#[cfg(any(windows, test))]
mod overlay;

#[derive(Default)]
struct BadgeState {
    applied: RefCell<Option<(u32, String)>>,
}

impl Global for BadgeState {}

pub fn init(cx: &mut App) {
    cx.set_global(BadgeState::default());
}

pub fn set_badge(count: u32, color: &str, window: &Window, cx: &App) {
    let next = (count, color.to_owned());
    let state = cx.global::<BadgeState>();
    if state.applied.borrow().as_ref() == Some(&next) {
        return;
    }
    *state.applied.borrow_mut() = Some(next);
    let rgba = mutualzz_ui_core::parse_color(color)
        .unwrap_or_else(|| mutualzz_ui_core::hex(crate::stores::app_store::DEFAULT_BADGE_COLOR))
        .to_rgb();
    apply_overlay(count, rgba, window);
}

#[cfg(windows)]
fn apply_overlay(count: u32, color: gpui::Rgba, window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
    use windows::core::HSTRING;

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as _);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let taskbar: ITaskbarList3 =
            match CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) {
                Ok(taskbar) => taskbar,
                Err(error) => {
                    eprintln!("failed to create the taskbar list: {error}");
                    return;
                }
            };
        if taskbar.HrInit().is_err() {
            return;
        }
        if count == 0 {
            let _ = taskbar.SetOverlayIcon(hwnd, HICON::default(), &HSTRING::new());
            return;
        }
        let Some(icon) = crate::main_process::native_icon::create_icon(
            &overlay::render_badge(count, color),
            overlay::BADGE_SIZE,
        ) else {
            return;
        };
        let description = HSTRING::from(mutualzz_i18n::t_count(
            "common:notifications.unreadMentions",
            count as i64,
            &[],
        ));
        if let Err(error) = taskbar.SetOverlayIcon(hwnd, icon, &description) {
            eprintln!("failed to set the taskbar badge: {error}");
        }
        let _ = DestroyIcon(icon);
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn apply_overlay(count: u32, _color: gpui::Rgba, _window: &Window) {
    launcher::set_count(count);
}

#[cfg(target_os = "macos")]
fn apply_overlay(count: u32, _color: gpui::Rgba, _window: &Window) {
    crate::main_process::macos::set_dock_badge(count);
}
