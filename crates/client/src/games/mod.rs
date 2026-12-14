mod fallback_catalog;
pub mod registry;

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::presence::PresenceActivity;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameArgMatcher {
    pub exe: String,
    pub includes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCatalogEntry {
    pub id: String,
    pub name: String,
    pub exes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arg_matchers: Option<Vec<GameArgMatcher>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGame {
    pub id: String,
    pub name: String,
    pub exes: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteGameCatalog {
    #[serde(default)]
    pub updated_at: Option<i64>,
    #[serde(default)]
    pub games: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePreference {
    pub share: bool,
    pub overlay: bool,
    pub last_played_at: Option<i64>,
    pub display_name: Option<String>,
    pub last_exe_path: Option<String>,
    pub cover_image_id: Option<String>,
    pub icon_image_id: Option<String>,
}

impl Default for GamePreference {
    fn default() -> Self {
        Self {
            share: true,
            overlay: true,
            last_played_at: None,
            display_name: None,
            last_exe_path: None,
            cover_image_id: None,
            icon_image_id: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessInfo {
    pub name: String,
    pub pid: u32,
    pub command_line: Option<String>,
    pub path: Option<String>,
}

const GENERIC_RUNTIME_EXES: [&str; 16] = [
    "sh.exe",
    "bash.exe",
    "zsh.exe",
    "fish.exe",
    "dash.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "java.exe",
    "javaw.exe",
    "python.exe",
    "pythonw.exe",
    "python3.exe",
    "node.exe",
    "electron.exe",
];

const MINECRAFT_CLIENT_MARKERS: &[&str] = &["net.minecraft.client", "knotclient", "forgeclient"];

pub fn is_generic_runtime_exe(exe: &str) -> bool {
    let key = normalize_exe(exe);
    !key.is_empty() && GENERIC_RUNTIME_EXES.contains(&key.as_str())
}

pub fn normalize_exe(exe: &str) -> String {
    let key = exe.trim().to_lowercase();
    if key.is_empty() || key.ends_with(".exe") {
        key
    } else {
        format!("{key}.exe")
    }
}

fn process_base_name(name: &str) -> String {
    normalize_exe(name.rsplit(['/', '\\']).next().unwrap_or(name))
}

pub fn fallback_catalog() -> Vec<GameCatalogEntry> {
    fallback_catalog::FALLBACK_GAME_CATALOG
        .iter()
        .map(|(id, name, exes, matchers)| GameCatalogEntry {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            exes: exes.iter().map(|exe| (*exe).to_owned()).collect(),
            arg_matchers: (!matchers.is_empty()).then(|| {
                matchers
                    .iter()
                    .map(|(exe, includes)| GameArgMatcher {
                        exe: (*exe).to_owned(),
                        includes: includes.iter().map(|item| (*item).to_owned()).collect(),
                    })
                    .collect()
            }),
        })
        .collect()
}

pub fn normalize_remote_entry(value: &serde_json::Value) -> Option<GameCatalogEntry> {
    let id = value.get("id")?.as_str()?.trim().to_owned();
    let name = value.get("name")?.as_str()?.trim().to_owned();
    let exes: Vec<String> = value
        .get("exes")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(|exe| exe.trim().to_lowercase())
        .filter(|exe| !exe.is_empty() && !is_generic_runtime_exe(exe))
        .collect();
    if id.is_empty() || name.is_empty() || exes.is_empty() {
        return None;
    }
    Some(GameCatalogEntry {
        id,
        name,
        exes,
        arg_matchers: None,
    })
}

struct CatalogOverride {
    match_exes: &'static [&'static str],
    name: &'static str,
    exes: &'static [&'static str],
    arg_matchers: &'static [(&'static str, &'static [&'static str])],
}

const GAME_CATALOG_OVERRIDES: [CatalogOverride; 1] = [CatalogOverride {
    match_exes: &["minecraft.exe", "minecraft.windows.exe"],
    name: "Minecraft",
    exes: &["minecraft.exe", "minecraft.windows.exe"],
    arg_matchers: &[
        ("javaw.exe", MINECRAFT_CLIENT_MARKERS),
        ("java.exe", MINECRAFT_CLIENT_MARKERS),
    ],
}];

pub fn apply_catalog_overrides(mut entries: Vec<GameCatalogEntry>) -> Vec<GameCatalogEntry> {
    for catalog_override in &GAME_CATALOG_OVERRIDES {
        let Some(target) = entries.iter_mut().find(|entry| {
            entry.exes.iter().any(|exe| {
                catalog_override
                    .match_exes
                    .iter()
                    .any(|needle| needle.eq_ignore_ascii_case(exe))
            })
        }) else {
            continue;
        };
        target.name = catalog_override.name.to_owned();
        target.exes = catalog_override
            .exes
            .iter()
            .map(|exe| exe.trim().to_lowercase())
            .collect();
        target.arg_matchers = Some(
            catalog_override
                .arg_matchers
                .iter()
                .map(|(exe, includes)| GameArgMatcher {
                    exe: exe.trim().to_lowercase(),
                    includes: includes.iter().map(|item| item.to_lowercase()).collect(),
                })
                .collect(),
        );
    }
    entries
}

pub fn build_catalog(
    official: &[GameCatalogEntry],
    custom: &[CustomGame],
) -> Vec<GameCatalogEntry> {
    let official_exes: BTreeSet<String> = official
        .iter()
        .flat_map(|entry| entry.exes.iter().map(|exe| normalize_exe(exe)))
        .collect();
    let mut by_id: Vec<GameCatalogEntry> = Vec::new();
    let mut upsert =
        |entry: GameCatalogEntry| match by_id.iter_mut().find(|existing| existing.id == entry.id) {
            Some(existing) => *existing = entry,
            None => by_id.push(entry),
        };
    for entry in official {
        upsert(GameCatalogEntry {
            id: entry.id.clone(),
            name: entry.name.clone(),
            exes: entry.exes.iter().map(|exe| normalize_exe(exe)).collect(),
            arg_matchers: entry.arg_matchers.as_ref().map(|matchers| {
                matchers
                    .iter()
                    .map(|matcher| GameArgMatcher {
                        exe: normalize_exe(&matcher.exe),
                        includes: matcher
                            .includes
                            .iter()
                            .map(|item| item.to_lowercase())
                            .collect(),
                    })
                    .collect()
            }),
        });
    }
    for game in custom {
        let exes: Vec<String> = game.exes.iter().map(|exe| normalize_exe(exe)).collect();
        if exes.iter().any(|exe| official_exes.contains(exe)) {
            continue;
        }
        upsert(GameCatalogEntry {
            id: game.id.clone(),
            name: game.name.clone(),
            exes,
            arg_matchers: None,
        });
    }
    by_id
}

pub fn catalog_exe_filter(catalog: &[GameCatalogEntry]) -> Vec<String> {
    let mut exes = BTreeSet::new();
    for entry in catalog {
        exes.extend(entry.exes.iter().map(|exe| normalize_exe(exe)));
        for matcher in entry.arg_matchers.iter().flatten() {
            exes.insert(normalize_exe(&matcher.exe));
        }
    }
    exes.into_iter().collect()
}

pub fn process_matches_game(process: &ProcessInfo, entry: &GameCatalogEntry) -> bool {
    let key = process_base_name(&process.name);
    if key.is_empty() {
        return false;
    }
    if entry.exes.contains(&key) {
        return true;
    }
    let command_line = process
        .command_line
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    entry.arg_matchers.iter().flatten().any(|matcher| {
        matcher.exe == key
            && matcher
                .includes
                .iter()
                .any(|needle| command_line.contains(&needle.to_lowercase()))
    })
}

pub fn match_games(
    processes: &[ProcessInfo],
    catalog: &[GameCatalogEntry],
) -> Vec<GameCatalogEntry> {
    let mut by_exe: HashMap<String, Vec<&GameCatalogEntry>> = HashMap::new();
    for entry in catalog {
        for exe in &entry.exes {
            by_exe.entry(normalize_exe(exe)).or_default().push(entry);
        }
    }
    let with_matchers: Vec<&GameCatalogEntry> = catalog
        .iter()
        .filter(|entry| {
            entry
                .arg_matchers
                .as_ref()
                .is_some_and(|matchers| !matchers.is_empty())
        })
        .collect();
    let mut matched: Vec<GameCatalogEntry> = Vec::new();
    let mut insert = |entry: &GameCatalogEntry| match matched
        .iter_mut()
        .find(|existing| existing.id == entry.id)
    {
        Some(existing) => *existing = entry.clone(),
        None => matched.push(entry.clone()),
    };
    for process in processes {
        let key = process_base_name(&process.name);
        for entry in by_exe.get(&key).into_iter().flatten() {
            insert(entry);
        }
        for entry in &with_matchers {
            if process_matches_game(process, entry) {
                insert(entry);
            }
        }
    }
    matched
}

pub fn find_matching_process<'process>(
    entry: &GameCatalogEntry,
    processes: &'process [ProcessInfo],
) -> Option<&'process ProcessInfo> {
    processes
        .iter()
        .find(|process| process_matches_game(process, entry))
}

pub fn is_full_exe_path(value: Option<&str>) -> bool {
    let Some(trimmed) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    trimmed.contains(['\\', '/'])
        || (trimmed.len() >= 2
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':')
}

pub fn is_registered_application_id(application_id: &str) -> bool {
    !application_id.is_empty()
        && application_id.len() <= 19
        && application_id.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn resolve_rpc_activity_name(
    catalog: &[GameCatalogEntry],
    application_id: Option<&str>,
    activity_name: Option<&str>,
) -> String {
    let named = activity_name.map(str::trim).filter(|name| !name.is_empty());
    if let Some(name) = named.filter(|name| *name != "Unknown Game") {
        return name.to_owned();
    }
    if let Some(official) = application_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .and_then(|id| catalog.iter().find(|entry| entry.id == id))
    {
        return official.name.clone();
    }
    named.unwrap_or("Unknown Game").to_owned()
}

pub fn playing_activity(entry: &GameCatalogEntry) -> PresenceActivity {
    PresenceActivity {
        activity_type: "playing".to_owned(),
        name: Some(entry.name.clone()),
        application_id: Some(entry.id.clone()),
        ..PresenceActivity::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str, command_line: Option<&str>) -> ProcessInfo {
        ProcessInfo {
            name: name.to_owned(),
            pid: 1,
            command_line: command_line.map(str::to_owned),
            path: None,
        }
    }

    #[test]
    fn fallback_catalog_has_minecraft_java_matchers() {
        let catalog = build_catalog(&apply_catalog_overrides(fallback_catalog()), &[]);
        let filter = catalog_exe_filter(&catalog);
        assert!(filter.contains(&"javaw.exe".to_owned()));
        let matched = match_games(
            &[process(
                "javaw.exe",
                Some("C:\\java\\javaw.exe -cp net.minecraft.client.main.Main"),
            )],
            &catalog,
        );
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].id, "minecraft");
        assert!(match_games(&[process("javaw.exe", Some("-jar other.jar"))], &catalog).is_empty());
        assert!(
            match_games(
                &[process(
                    "java",
                    Some("java -cp net.minecraft.server.Main nogui")
                )],
                &catalog,
            )
            .is_empty()
        );
        assert_eq!(
            match_games(
                &[process(
                    "java",
                    Some("java net.fabricmc.loader.impl.launch.knot.KnotClient")
                )],
                &catalog,
            )[0]
            .id,
            "minecraft"
        );
    }

    #[test]
    fn remote_entries_drop_generic_runtime_exes() {
        let shell = serde_json::json!({ "id": "1", "name": "SUPERHOT", "exes": ["sh.exe", "superhot.exe"] });
        assert_eq!(
            normalize_remote_entry(&shell).map(|entry| entry.exes),
            Some(vec!["superhot.exe".to_owned()])
        );
        let java = serde_json::json!({ "id": "2", "name": "Illarion", "exes": ["java.exe"] });
        assert!(normalize_remote_entry(&java).is_none());
        let catalog = build_catalog(&[normalize_remote_entry(&shell).unwrap()], &[]);
        assert!(match_games(&[process("sh", None)], &catalog).is_empty());
    }

    #[test]
    fn exe_names_match_case_insensitively_with_paths() {
        let catalog = build_catalog(&fallback_catalog(), &[]);
        let matched = match_games(&[process("C:\\Games\\CS2.EXE", None)], &catalog);
        assert_eq!(matched[0].name, "Counter-Strike 2");
    }

    #[test]
    fn custom_games_with_official_exes_are_ignored() {
        let custom = CustomGame {
            id: "custom-1".to_owned(),
            name: "My CS".to_owned(),
            exes: vec!["cs2".to_owned()],
            created_at: 0,
        };
        let catalog = build_catalog(&fallback_catalog(), std::slice::from_ref(&custom));
        assert!(!catalog.iter().any(|entry| entry.id == "custom-1"));
        let own = CustomGame {
            exes: vec!["mygame".to_owned()],
            ..custom
        };
        let catalog = build_catalog(&fallback_catalog(), &[own]);
        assert!(catalog.iter().any(|entry| entry.exes == ["mygame.exe"]));
    }

    #[test]
    fn remote_entries_need_id_name_and_exes() {
        let valid = serde_json::json!({ "id": "1", "name": " Game ", "exes": ["A.EXE", ""] });
        assert_eq!(
            normalize_remote_entry(&valid).map(|entry| (entry.name, entry.exes)),
            Some(("Game".to_owned(), vec!["a.exe".to_owned()]))
        );
        assert!(
            normalize_remote_entry(&serde_json::json!({ "id": "1", "name": "x", "exes": [] }))
                .is_none()
        );
    }

    #[test]
    fn full_exe_paths_are_detected() {
        assert!(is_full_exe_path(Some("C:\\Games\\a.exe")));
        assert!(is_full_exe_path(Some("D:")));
        assert!(!is_full_exe_path(Some("a.exe")));
        assert!(!is_full_exe_path(None));
    }
}
