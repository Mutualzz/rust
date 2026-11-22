use std::collections::{HashMap, HashSet};

use mutualzz_client::games::registry::WindowedProcess;
use mutualzz_client::games::{ProcessInfo, normalize_exe};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

fn is_java(name: &str) -> bool {
    name == "java.exe" || name == "javaw.exe"
}

pub fn path_from_command_line(command_line: &str) -> Option<String> {
    let trimmed = command_line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('"') {
        return rest
            .split('"')
            .next()
            .filter(|path| !path.is_empty())
            .map(str::to_owned);
    }
    trimmed.split_whitespace().next().map(str::to_owned)
}

pub fn scan_named_processes(filter_exes: &[String]) -> Vec<ProcessInfo> {
    let wanted: HashSet<String> = filter_exes
        .iter()
        .map(|exe| normalize_exe(exe))
        .filter(|exe| !exe.is_empty())
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    let mut seen: HashMap<String, (String, Pid)> = HashMap::new();
    for (pid, process) in system.processes() {
        let name = process.name().to_string_lossy().to_string();
        let key = name.to_lowercase();
        if !wanted.contains(&key) {
            continue;
        }
        let dedupe_key = if is_java(&key) {
            format!("{key}:{pid}")
        } else {
            key
        };
        seen.entry(dedupe_key).or_insert((name, *pid));
    }
    let pids: Vec<Pid> = seen.values().map(|(_name, pid)| *pid).collect();
    if pids.is_empty() {
        return Vec::new();
    }
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        ProcessRefreshKind::new()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    seen.into_values()
        .map(|(name, pid)| {
            let process = system.process(pid);
            let command_line = process
                .map(|process| {
                    process
                        .cmd()
                        .iter()
                        .map(|part| part.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|line| !line.trim().is_empty());
            let path = process
                .and_then(|process| process.exe())
                .map(|path| path.to_string_lossy().to_string())
                .or_else(|| command_line.as_deref().and_then(path_from_command_line));
            ProcessInfo {
                name,
                pid: pid.as_u32(),
                command_line,
                path,
            }
        })
        .collect()
}

#[cfg(windows)]
fn top_level_window_titles() -> HashMap<u32, String> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible,
    };

    unsafe extern "system" fn collect(hwnd: HWND, state: LPARAM) -> i32 {
        let titles = unsafe { &mut *(state as *mut HashMap<u32, String>) };
        unsafe {
            if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
                return 1;
            }
            let length = GetWindowTextLengthW(hwnd);
            if length <= 0 {
                return 1;
            }
            let mut buffer = vec![0_u16; length as usize + 1];
            let copied = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
            let title = String::from_utf16_lossy(&buffer[..copied.max(0) as usize]);
            if title.trim().is_empty() {
                return 1;
            }
            let mut pid = 0_u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            titles.entry(pid).or_insert(title);
        }
        1
    }

    let mut titles: HashMap<u32, String> = HashMap::new();
    unsafe {
        EnumWindows(
            Some(collect),
            &mut titles as *mut HashMap<u32, String> as LPARAM,
        );
    }
    titles
}

#[cfg(not(windows))]
fn top_level_window_titles() -> HashMap<u32, String> {
    HashMap::new()
}

pub fn scan_windowed_processes() -> Vec<WindowedProcess> {
    let titles = top_level_window_titles();
    if titles.is_empty() {
        return Vec::new();
    }
    let pids: Vec<Pid> = titles.keys().map(|pid| Pid::from_u32(*pid)).collect();
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        ProcessRefreshKind::new().with_exe(UpdateKind::Always),
    );
    titles
        .into_iter()
        .filter_map(|(pid, title)| {
            let process = system.process(Pid::from_u32(pid))?;
            let raw_name = process.name().to_string_lossy().to_string();
            let name = if raw_name.to_lowercase().ends_with(".exe") {
                raw_name
            } else {
                format!("{raw_name}.exe")
            };
            Some(WindowedProcess {
                name,
                pid,
                title: Some(title.trim().to_owned()),
                path: process.exe().map(|path| path.to_string_lossy().to_string()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_come_from_quoted_or_bare_command_lines() {
        assert_eq!(
            path_from_command_line("\"C:\\Program Files\\Game\\game.exe\" -flag").as_deref(),
            Some("C:\\Program Files\\Game\\game.exe")
        );
        assert_eq!(
            path_from_command_line("C:\\game.exe -flag").as_deref(),
            Some("C:\\game.exe")
        );
    }

    #[test]
    fn scanning_finds_the_current_test_process_by_name() {
        let current = std::env::current_exe().unwrap();
        let name = current.file_name().unwrap().to_string_lossy().to_string();
        let found = scan_named_processes(std::slice::from_ref(&name));
        assert!(
            found
                .iter()
                .any(|process| process.name.eq_ignore_ascii_case(&name))
        );
    }
}
