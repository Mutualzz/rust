#[cfg(not(any(windows, target_os = "macos")))]
mod wayland;

use std::time::Duration;

use user_idle::UserIdle;

pub const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(30);
const MIN_IDLE_THRESHOLD_SECONDS: u64 = 60;
#[cfg(not(any(windows, target_os = "macos")))]
const SCREEN_SAVERS: [(&str, &str); 5] = [
    (
        "org.freedesktop.ScreenSaver",
        "/org/freedesktop/ScreenSaver",
    ),
    ("org.cinnamon.ScreenSaver", "/org/cinnamon/ScreenSaver"),
    ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
    ("org.mate.ScreenSaver", "/org/mate/ScreenSaver"),
    ("org.xfce.ScreenSaver", "/org/xfce/ScreenSaver"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleState {
    Active,
    Idle,
    Locked,
}

pub fn threshold_seconds(threshold_ms: u64) -> u64 {
    (threshold_ms / 1000).max(MIN_IDLE_THRESHOLD_SECONDS)
}

fn idle_seconds() -> u64 {
    #[cfg(not(any(windows, target_os = "macos")))]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return wayland::idle_seconds()
            .or_else(mutter_idle_seconds)
            .unwrap_or(0);
    }
    UserIdle::get_time().map_or(0, |idle| idle.as_seconds())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn mutter_idle_seconds() -> Option<u64> {
    let bus = crate::main_process::session_bus::session_bus()?;
    let milliseconds: u64 = zbus::blocking::Proxy::new(
        &bus,
        "org.gnome.Mutter.IdleMonitor",
        "/org/gnome/Mutter/IdleMonitor/Core",
        "org.gnome.Mutter.IdleMonitor",
    )
    .and_then(|monitor| monitor.call("GetIdletime", &()))
    .ok()?;
    Some(milliseconds / 1000)
}

pub fn system_idle_state(threshold_ms: u64) -> IdleState {
    if is_session_locked() {
        return IdleState::Locked;
    }
    if idle_seconds() >= threshold_seconds(threshold_ms) {
        IdleState::Idle
    } else {
        IdleState::Active
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleTransition {
    GoIdle,
    ComeBack,
}

#[derive(Debug, Default)]
pub struct AutoIdle {
    last_state: Option<IdleState>,
    auto_idled: bool,
}

impl AutoIdle {
    pub fn observe(&mut self, state: IdleState, current_status: &str) -> Option<IdleTransition> {
        if self.last_state == Some(state) {
            return None;
        }
        self.last_state = Some(state);
        match state {
            IdleState::Idle | IdleState::Locked
                if !self.auto_idled && current_status == "online" =>
            {
                self.auto_idled = true;
                Some(IdleTransition::GoIdle)
            }
            IdleState::Active if self.auto_idled => {
                self.auto_idled = false;
                Some(IdleTransition::ComeBack)
            }
            _ => None,
        }
    }

    pub fn reevaluate(&mut self) {
        self.last_state = None;
    }
}

#[cfg(windows)]
fn is_session_locked() -> bool {
    use windows_sys::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory,
        WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETSCREENSAVERRUNNING, SystemParametersInfoW,
    };

    let mut buffer: windows_sys::core::PWSTR = std::ptr::null_mut();
    let mut bytes_returned = 0u32;
    let queried = unsafe {
        WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut bytes_returned,
        )
    };
    let mut locked = false;
    if queried != 0 && !buffer.is_null() {
        if bytes_returned as usize >= std::mem::size_of::<WTSINFOEXW>() {
            let info = unsafe { std::ptr::read_unaligned(buffer.cast::<WTSINFOEXW>()) };
            if info.Level == 1 {
                let session_flags = unsafe { info.Data.WTSInfoExLevel1.SessionFlags };
                locked = session_flags as u32 == WTS_SESSIONSTATE_LOCK;
            }
        }
        unsafe { WTSFreeMemory(buffer.cast()) };
    }
    if locked {
        return true;
    }
    let mut screensaver_running = 0i32;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING,
            0,
            (&mut screensaver_running as *mut i32).cast(),
            0,
        )
    };
    read != 0 && screensaver_running != 0
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_session_locked() -> bool {
    use crate::main_process::session_bus::{session_bus, system_bus};
    use zbus::blocking::Proxy;

    let hinted = system_bus().is_some_and(|bus| {
        Proxy::new(
            &bus,
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
        )
        .and_then(|session| session.get_property::<bool>("LockedHint"))
        .unwrap_or(false)
    });
    hinted || session_bus().is_some_and(|bus| is_screen_saver_active(&bus))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_screen_saver_active(bus: &zbus::blocking::Connection) -> bool {
    use zbus::blocking::Proxy;

    let Ok(daemon) = Proxy::new(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    ) else {
        return false;
    };
    SCREEN_SAVERS
        .iter()
        .filter(|(name, _path)| {
            daemon
                .call::<_, _, bool>("NameHasOwner", name)
                .unwrap_or(false)
        })
        .find_map(|(name, path)| {
            Proxy::new(bus, *name, *path, *name)
                .and_then(|screen_saver| screen_saver.call::<_, _, bool>("GetActive", &()))
                .ok()
        })
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
fn is_session_locked() -> bool {
    crate::main_process::macos::is_screen_locked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocked_session_is_not_reported_as_locked() {
        assert!(!is_session_locked());
    }

    #[test]
    fn threshold_has_a_one_minute_floor() {
        assert_eq!(threshold_seconds(30_000), 60);
        assert_eq!(threshold_seconds(300_000), 300);
    }

    #[test]
    fn only_auto_idles_from_online_and_returns_once() {
        let mut auto_idle = AutoIdle::default();
        assert_eq!(auto_idle.observe(IdleState::Active, "online"), None);
        assert_eq!(
            auto_idle.observe(IdleState::Idle, "online"),
            Some(IdleTransition::GoIdle)
        );
        assert_eq!(auto_idle.observe(IdleState::Idle, "idle"), None);
        assert_eq!(
            auto_idle.observe(IdleState::Active, "idle"),
            Some(IdleTransition::ComeBack)
        );

        let mut locked = AutoIdle::default();
        assert_eq!(
            locked.observe(IdleState::Locked, "online"),
            Some(IdleTransition::GoIdle)
        );

        let mut busy = AutoIdle::default();
        assert_eq!(busy.observe(IdleState::Idle, "dnd"), None);
        assert_eq!(busy.observe(IdleState::Active, "dnd"), None);
    }
}
