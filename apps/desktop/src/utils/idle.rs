use std::time::Duration;

use user_idle::UserIdle;

pub const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(30);
const MIN_IDLE_THRESHOLD_SECONDS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleState {
    Active,
    Idle,
    Locked,
}

pub fn threshold_seconds(threshold_ms: u64) -> u64 {
    (threshold_ms / 1000).max(MIN_IDLE_THRESHOLD_SECONDS)
}

pub fn system_idle_state(threshold_ms: u64) -> Option<IdleState> {
    if is_session_locked() {
        return Some(IdleState::Locked);
    }
    let idle_seconds = UserIdle::get_time().ok()?.as_seconds();
    Some(if idle_seconds >= threshold_seconds(threshold_ms) {
        IdleState::Idle
    } else {
        IdleState::Active
    })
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

#[cfg(not(windows))]
fn is_session_locked() -> bool {
    false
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
