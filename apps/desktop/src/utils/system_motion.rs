use gpui::App;

pub fn sync(cx: &mut App) {
    if mutualzz_ui::set_system_reduced_motion(prefers_reduced_motion()) {
        cx.refresh_windows();
    }
}

#[cfg(windows)]
fn prefers_reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut animations_enabled = 1i32;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations_enabled as *mut i32).cast(),
            0,
        )
    };
    read != 0 && animations_enabled == 0
}

#[cfg(not(any(windows, target_os = "macos")))]
fn prefers_reduced_motion() -> bool {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    static REDUCED: AtomicBool = AtomicBool::new(false);
    static WATCHER: OnceLock<()> = OnceLock::new();
    WATCHER.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("motion-setting".to_owned())
            .spawn(|| {
                if let Err(error) = watch_animations(|enabled| {
                    REDUCED.store(!enabled, Ordering::Relaxed);
                }) {
                    eprintln!("failed to read the animation setting: {error}");
                }
            });
    });
    REDUCED.load(Ordering::Relaxed)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn watch_animations(on_change: impl Fn(bool)) -> zbus::Result<()> {
    use zbus::blocking::{MessageIterator, Proxy};
    use zbus::zvariant::{OwnedValue, Value};
    use zbus::{MatchRule, message};

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const INTERFACE: &str = "org.freedesktop.portal.Settings";
    const NAMESPACE: &str = "org.gnome.desktop.interface";
    const KEY: &str = "enable-animations";

    let Some(bus) = crate::main_process::session_bus::session_bus() else {
        return Ok(());
    };
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(DESTINATION)?
        .path(PATH)?
        .interface(INTERFACE)?
        .member("SettingChanged")?
        .build();
    let changes = MessageIterator::for_match_rule(rule, &bus, None)?;
    let settings = Proxy::new(&bus, DESTINATION, PATH, INTERFACE)?;
    if let Ok(value) = settings.call::<_, _, OwnedValue>("ReadOne", &(NAMESPACE, KEY))
        && let Ok(enabled) = bool::try_from(value)
    {
        on_change(enabled);
    }
    for change in changes {
        let change = change?;
        let body = change.body();
        if let Ok((namespace, key, value)) = body.deserialize::<(String, String, Value<'_>)>()
            && namespace == NAMESPACE
            && key == KEY
            && let Value::Bool(enabled) = value
        {
            on_change(enabled);
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn prefers_reduced_motion() -> bool {
    crate::main_process::macos::prefers_reduced_motion()
}
