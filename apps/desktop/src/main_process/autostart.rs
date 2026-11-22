const AUTOSTART_NAME: &str = if cfg!(debug_assertions) {
    "Mutualzz (Rust dev)"
} else {
    "Mutualzz"
};

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart_command() -> Option<String> {
    let executable = std::env::current_exe().ok()?;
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
pub fn get_autostart() -> bool {
    let registered = crate::main_process::registry::get_string(RUN_KEY, AUTOSTART_NAME);
    registered.is_some() && registered == autostart_command()
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> bool {
    let _ = (AUTOSTART_NAME, autostart_command());
    false
}

#[cfg(not(windows))]
pub fn get_autostart() -> bool {
    false
}
