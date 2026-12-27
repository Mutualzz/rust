use std::collections::{BTreeMap, HashSet};

use crate::games::{CustomGame, GameCatalogEntry, normalize_exe};

pub const SHELL_PROCESS_DENYLIST: [&str; 9] = [
    "explorer.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "securityhealthsystray.exe",
    "systemsettings.exe",
    "lockapp.exe",
];

const TITLE_SEPARATORS: [&str; 4] = [" — ", " – ", " - ", " | "];
const MAX_SUGGESTED_LENGTH: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowedProcess {
    pub name: String,
    pub pid: u32,
    pub title: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOption {
    pub exe: String,
    pub label: String,
    pub suggested_name: String,
    pub path: Option<String>,
}

pub fn exe_base_name(name: &str) -> String {
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim()
        .to_owned()
}

pub fn display_name_from_exe(exe: &str) -> String {
    let base = exe_base_name(exe);
    let without_extension = base
        .strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(&base);
    without_extension
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn suggested_display_name(name: &str, title: Option<&str>) -> String {
    let Some(title) = title.map(str::trim).filter(|title| !title.is_empty()) else {
        return display_name_from_exe(name);
    };
    let mut parts = vec![title.to_owned()];
    for separator in TITLE_SEPARATORS {
        parts = parts
            .iter()
            .flat_map(|part| part.split(separator).map(str::to_owned).collect::<Vec<_>>())
            .collect();
    }
    let primary = parts
        .iter()
        .map(|part| part.trim())
        .find(|part| part.chars().count() >= 2)
        .unwrap_or(title)
        .to_owned();
    if primary.chars().count() <= MAX_SUGGESTED_LENGTH {
        primary
    } else {
        title
            .chars()
            .take(MAX_SUGGESTED_LENGTH)
            .collect::<String>()
            .trim()
            .to_owned()
    }
}

pub fn custom_game_id(name: &str, now_ms: i64) -> String {
    let mut slug = String::new();
    for character in name.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let mut base36 = String::new();
    let mut remaining = now_ms.max(0) as u64;
    loop {
        let digit = (remaining % 36) as u32;
        base36.insert(0, std::char::from_digit(digit, 36).unwrap_or('0'));
        remaining /= 36;
        if remaining == 0 {
            break;
        }
    }
    format!("custom-{slug}-{base36}")
}

pub fn is_official_exe(official: &[GameCatalogEntry], exe: &str) -> bool {
    let key = normalize_exe(exe);
    !key.is_empty()
        && official.iter().any(|entry| {
            entry
                .exes
                .iter()
                .any(|candidate| normalize_exe(candidate) == key)
        })
}

pub fn build_add_options(
    processes: &[WindowedProcess],
    official: &[GameCatalogEntry],
    custom: &[CustomGame],
) -> Vec<ProcessOption> {
    let known_custom: HashSet<String> = custom
        .iter()
        .flat_map(|game| game.exes.iter().map(|exe| exe.to_lowercase()))
        .collect();
    let mut unique: BTreeMap<String, ProcessOption> = BTreeMap::new();
    for process in processes {
        let exe = exe_base_name(&process.name);
        let key = exe.to_lowercase();
        if exe.is_empty()
            || !key.ends_with(".exe")
            || SHELL_PROCESS_DENYLIST.contains(&key.as_str())
            || is_official_exe(official, &key)
            || known_custom.contains(&key)
        {
            continue;
        }
        let suggested_name = suggested_display_name(&process.name, process.title.as_deref());
        let has_title = process
            .title
            .as_deref()
            .is_some_and(|title| !title.trim().is_empty());
        let label = if has_title {
            format!("{suggested_name} ({exe})")
        } else {
            exe.clone()
        };
        let replace = unique
            .get(&key)
            .is_none_or(|existing| !existing.label.contains('(') && has_title);
        if replace {
            unique.insert(
                key,
                ProcessOption {
                    exe,
                    label,
                    suggested_name,
                    path: process.path.clone(),
                },
            );
        }
    }
    let mut options: Vec<ProcessOption> = unique.into_values().collect();
    options.sort_by_key(|option| option.label.to_lowercase());
    options
}

fn plural(count: i64, unit: &str) -> String {
    if count == 1 {
        format!("Last played {count} {unit} ago")
    } else {
        format!("Last played {count} {unit}s ago")
    }
}

pub fn format_last_played(at: Option<i64>, now_ms: i64) -> String {
    let Some(at) = at else {
        return "Not played yet".to_owned();
    };
    let difference = (now_ms - at).max(0);
    if difference < 60_000 {
        return "Now playing!".to_owned();
    }
    let minutes = difference / 60_000;
    if minutes < 60 {
        return plural(minutes, "minute");
    }
    let hours = minutes / 60;
    if hours < 24 {
        return plural(hours, "hour");
    }
    plural(hours / 24, "day")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str, title: Option<&str>) -> WindowedProcess {
        WindowedProcess {
            name: name.to_owned(),
            pid: 1,
            title: title.map(str::to_owned),
            path: None,
        }
    }

    #[test]
    fn names_come_from_titles_or_exes() {
        assert_eq!(
            display_name_from_exe("C:\\Games\\my_cool-game.exe"),
            "my cool game"
        );
        assert_eq!(
            suggested_display_name("game.exe", Some("Hollow Knight — Main Menu")),
            "Hollow Knight"
        );
        assert_eq!(suggested_display_name("tool.exe", None), "tool");
    }

    #[test]
    fn ids_slug_the_name_with_base36_time() {
        assert_eq!(custom_game_id("My Game!!", 35), "custom-my-game-z");
        assert_eq!(custom_game_id("  A  B ", 36), "custom-a-b-10");
    }

    #[test]
    fn add_options_skip_shell_official_and_known_custom() {
        let official = vec![GameCatalogEntry {
            id: "cs".to_owned(),
            name: "CS".to_owned(),
            exes: vec!["cs2.exe".to_owned()],
            paths: None,
            arg_matchers: None,
        }];
        let custom = vec![CustomGame {
            id: "custom-x".to_owned(),
            name: "X".to_owned(),
            exes: vec!["x.exe".to_owned()],
            created_at: 0,
        }];
        let options = build_add_options(
            &[
                process("explorer.exe", Some("Files")),
                process("cs2.exe", None),
                process("x.exe", None),
                process("editor.exe", None),
                process("editor.exe", Some("Notes - Editor")),
                process("helper", None),
            ],
            &official,
            &custom,
        );
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].label, "Notes (editor.exe)");
        assert_eq!(options[0].suggested_name, "Notes");
    }

    #[test]
    fn last_played_text_matches_electron() {
        assert_eq!(format_last_played(None, 0), "Not played yet");
        assert_eq!(format_last_played(Some(0), 30_000), "Now playing!");
        assert_eq!(
            format_last_played(Some(0), 60_000),
            "Last played 1 minute ago"
        );
        assert_eq!(
            format_last_played(Some(0), 3 * 3_600_000),
            "Last played 3 hours ago"
        );
        assert_eq!(
            format_last_played(Some(0), 2 * 86_400_000),
            "Last played 2 days ago"
        );
    }
}
