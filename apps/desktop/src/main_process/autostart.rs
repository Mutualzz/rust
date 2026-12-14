#[cfg(not(target_os = "macos"))]
const AUTOSTART_NAME: &str = if cfg!(debug_assertions) {
    "Mutualzz (Rust dev)"
} else {
    "Mutualzz"
};

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(not(any(windows, target_os = "macos")))]
const AUTOSTART_FILE: &str = if cfg!(debug_assertions) {
    "mutualzz-rust-dev.desktop"
} else {
    "mutualzz.desktop"
};

#[cfg(windows)]
fn autostart_command() -> Option<String> {
    let bootstrapper = (!cfg!(debug_assertions))
        .then(|| {
            crate::main_process::updater::updater_data_dir()
                .map(|directory| directory.join("Update.exe"))
        })
        .flatten()
        .filter(|path| path.is_file());
    let executable = match bootstrapper {
        Some(path) => path,
        None => std::env::current_exe().ok()?,
    };
    Some(format!("\"{}\"", executable.display()))
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> bool {
    use crate::main_process::registry;
    if !enabled {
        return registry::delete_value(RUN_KEY, AUTOSTART_NAME);
    }
    autostart_command()
        .is_some_and(|command| registry::set_string(RUN_KEY, Some(AUTOSTART_NAME), &command))
}

#[cfg(windows)]
pub fn repair_autostart() {
    use crate::main_process::registry;
    let Some(registered) = registry::get_string(RUN_KEY, AUTOSTART_NAME) else {
        return;
    };
    let Some(command) = autostart_command() else {
        return;
    };
    if registered != command && !registry::set_string(RUN_KEY, Some(AUTOSTART_NAME), &command) {
        eprintln!("failed to repair start at login");
    }
}

#[cfg(windows)]
pub fn get_autostart() -> bool {
    let registered = crate::main_process::registry::get_string(RUN_KEY, AUTOSTART_NAME);
    registered.is_some() && registered == autostart_command()
}

#[cfg(target_os = "macos")]
pub fn set_autostart(enabled: bool) -> bool {
    crate::main_process::macos::set_login_item(enabled)
}

#[cfg(target_os = "macos")]
pub fn get_autostart() -> bool {
    crate::main_process::macos::is_login_item()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn with_autostart_entry<Output>(
    action: impl FnOnce(
        &crate::main_process::desktop_entry::DesktopEntry<'_>,
        &std::path::Path,
    ) -> Output,
) -> Option<Output> {
    let executable = match std::env::var_os("APPIMAGE") {
        Some(appimage) => std::path::PathBuf::from(appimage),
        None => {
            let current_exe = std::env::current_exe().ok()?;
            current_exe
                .parent()
                .map(|directory| directory.join("mutualzz"))
                .filter(|path| !cfg!(debug_assertions) && path.is_file())
                .unwrap_or(current_exe)
        }
    };
    let path = dirs::config_dir()?.join("autostart").join(AUTOSTART_FILE);
    let entry = crate::main_process::desktop_entry::DesktopEntry {
        name: AUTOSTART_NAME,
        executable: &executable,
        argument: None,
        extra_lines: &[],
    };
    Some(action(&entry, &path))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn set_autostart(enabled: bool) -> bool {
    with_autostart_entry(|entry, path| {
        let result = if enabled {
            entry.write(path)
        } else if path.exists() {
            std::fs::remove_file(path)
        } else {
            Ok(())
        };
        result
            .inspect_err(|error| eprintln!("failed to change start at login: {error}"))
            .is_ok()
    })
    .unwrap_or(false)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn repair_autostart() {
    with_autostart_entry(|entry, path| {
        if path.exists()
            && !entry.is_written(path)
            && let Err(error) = entry.write(path)
        {
            eprintln!("failed to repair start at login: {error}");
        }
    });
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn get_autostart() -> bool {
    with_autostart_entry(|entry, path| entry.is_written(path)).unwrap_or(false)
}
