pub use native::{scan_named_processes, scan_windowed_processes};

#[cfg(windows)]
mod native {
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
}

#[cfg(not(windows))]
mod native {
    use mutualzz_client::games::registry::WindowedProcess;
    use mutualzz_client::games::{ProcessInfo, normalize_exe};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    pub fn process_from_command_line(pid: u32, command_line: &str) -> Option<ProcessInfo> {
        let command_line = command_line.trim();
        let name = command_line.split_whitespace().next()?.to_owned();
        Some(ProcessInfo {
            path: name.starts_with('/').then(|| name.clone()),
            command_line: Some(command_line.to_owned()),
            name,
            pid,
        })
    }

    pub fn matches_any(name: &str, wanted: &[String]) -> bool {
        let name = name.to_lowercase();
        let base = name.rsplit(['/', '\\']).next().unwrap_or(&name);
        let normalized = normalize_exe(base);
        wanted.iter().any(|exe| {
            base == exe
                || base == exe.strip_suffix(".exe").unwrap_or(exe)
                || normalized == normalize_exe(exe)
                || name.contains(exe.as_str())
        })
    }

    fn scan_processes() -> Vec<ProcessInfo> {
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::new().with_cmd(UpdateKind::Always),
        );
        system
            .processes()
            .iter()
            .filter(|(_pid, process)| process.thread_kind().is_none())
            .filter_map(|(pid, process)| {
                let command_line = process
                    .cmd()
                    .iter()
                    .map(|part| part.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");
                process_from_command_line(pid.as_u32(), &command_line)
            })
            .collect()
    }

    pub fn scan_named_processes(filter_exes: &[String]) -> Vec<ProcessInfo> {
        let wanted: Vec<String> = filter_exes
            .iter()
            .map(|exe| exe.trim().to_lowercase())
            .filter(|exe| !exe.is_empty())
            .collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        scan_processes()
            .into_iter()
            .filter(|process| matches_any(&process.name, &wanted))
            .collect()
    }

    pub fn scan_windowed_processes() -> Vec<WindowedProcess> {
        scan_processes()
            .into_iter()
            .map(|process| WindowedProcess {
                name: process.name,
                pid: process.pid,
                title: None,
                path: process.path,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn paths_come_from_quoted_or_bare_command_lines() {
        assert_eq!(
            native::path_from_command_line("\"C:\\Program Files\\Game\\game.exe\" -flag")
                .as_deref(),
            Some("C:\\Program Files\\Game\\game.exe")
        );
        assert_eq!(
            native::path_from_command_line("C:\\game.exe -flag").as_deref(),
            Some("C:\\game.exe")
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn the_first_word_of_a_command_line_names_the_process() {
        let native_game = native::process_from_command_line(7, "/opt/game/bin/game --fullscreen")
            .expect("process");
        assert_eq!(native_game.name, "/opt/game/bin/game");
        assert_eq!(native_game.path.as_deref(), Some("/opt/game/bin/game"));
        assert_eq!(
            native_game.command_line.as_deref(),
            Some("/opt/game/bin/game --fullscreen")
        );
        let wine_game =
            native::process_from_command_line(8, "Z:\\games\\Game.exe").expect("process");
        assert_eq!(wine_game.path, None);
        assert_eq!(native::process_from_command_line(9, "   "), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn processes_match_exe_names_like_electron() {
        let wanted = vec!["valheim.exe".to_owned(), "java.exe".to_owned()];
        assert!(native::matches_any("/home/me/valheim.exe", &wanted));
        assert!(native::matches_any("/usr/bin/java", &wanted));
        assert!(native::matches_any("Z:\\games\\Valheim.exe", &wanted));
        assert!(!native::matches_any("/usr/bin/firefox", &wanted));
    }

    #[test]
    fn scanning_finds_the_current_test_process_by_name() {
        let current = std::env::current_exe().unwrap();
        let name = current.file_name().unwrap().to_string_lossy().to_string();
        let found = scan_named_processes(std::slice::from_ref(&name));
        assert!(found.iter().any(|process| {
            process
                .name
                .rsplit(['/', '\\'])
                .next()
                .is_some_and(|base| base.eq_ignore_ascii_case(&name))
        }));
    }
}
