use std::path::{Path, PathBuf};

use crate::main_process::desktop_entry::DesktopEntry;

const ICON_PNG: &[u8] = include_bytes!("../../assets/icons/base/icon.png");
const ENTRY_FILE: &str = "mutualzz.desktop";

pub fn add_appimage_to_menu() {
    let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return;
    };

    let _ = std::thread::Builder::new()
        .name("app-menu-entry".to_owned())
        .spawn(move || {
            if let Err(error) = write_menu_entry(&appimage) {
                eprintln!("failed to add Mutualzz to the app menu: {error}");
            }
        });
}

fn launches_appimage(entry_text: &str, appimage: &str) -> bool {
    let mut lines = entry_text.lines().map(str::trim);
    if lines.clone().any(|line| line == "NoDisplay=true") {
        return false;
    }
    lines.any(|line| line.starts_with("Exec=") && line.contains(appimage))
}

fn has_other_menu_entry(applications_directory: &Path, appimage: &Path) -> bool {
    let appimage = appimage.to_string_lossy();
    let Ok(entries) = std::fs::read_dir(applications_directory) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        file_name.ends_with(".desktop")
            && file_name != ENTRY_FILE
            && std::fs::read_to_string(entry.path())
                .is_ok_and(|entry_text| launches_appimage(&entry_text, &appimage))
    })
}

fn write_menu_entry(appimage: &Path) -> std::io::Result<()> {
    let Some(data_directory) = dirs::data_dir() else {
        return Ok(());
    };
    let applications_directory = data_directory.join("applications");
    let entry_path = applications_directory.join(ENTRY_FILE);
    if has_other_menu_entry(&applications_directory, appimage) {
        return match std::fs::remove_file(&entry_path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }

    let icon_directory = data_directory.join("icons/hicolor/512x512/apps");
    std::fs::create_dir_all(&icon_directory)?;
    std::fs::write(icon_directory.join("mutualzz.png"), ICON_PNG)?;

    DesktopEntry {
        name: "Mutualzz",
        executable: appimage,
        argument: None,
        extra_lines: &[
            "Icon=mutualzz",
            "Categories=Network;InstantMessaging;Chat;",
            "StartupWMClass=mutualzz",
            "Terminal=false",
        ],
    }
    .write(&entry_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPIMAGE: &str = "/home/user/Applications/Mutualzz.AppImage";

    #[test]
    fn visible_entries_for_the_appimage_count() {
        let entry_text =
            "[Desktop Entry]\nName=Mutualzz\nExec=/home/user/Applications/Mutualzz.AppImage %U\n";
        assert!(launches_appimage(entry_text, APPIMAGE));
    }

    #[test]
    fn hidden_and_unrelated_entries_do_not_count() {
        let hidden = "[Desktop Entry]\nExec=\"/home/user/Applications/Mutualzz.AppImage\" %u\nNoDisplay=true\n";
        let unrelated = "[Desktop Entry]\nExec=/usr/bin/firefox %u\n";
        assert!(!launches_appimage(hidden, APPIMAGE));
        assert!(!launches_appimage(unrelated, APPIMAGE));
    }
}
