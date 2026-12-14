use std::io;
use std::path::{Path, PathBuf};

pub fn app_executable() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(appimage) => Ok(PathBuf::from(appimage)),
        None => std::env::current_exe(),
    }
}

pub struct DesktopEntry<'entry> {
    pub name: &'entry str,
    pub executable: &'entry Path,
    pub argument: Option<&'entry str>,
    pub extra_lines: &'entry [&'entry str],
}

fn quoted(executable: &Path) -> String {
    let mut quoted = String::from("\"");
    for character in executable.to_string_lossy().chars() {
        match character {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(character);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

impl DesktopEntry<'_> {
    pub fn text(&self) -> String {
        let mut exec = quoted(self.executable);
        if let Some(argument) = self.argument {
            exec.push(' ');
            exec.push_str(argument);
        }
        let mut text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={exec}\n",
            self.name
        );
        for line in self.extra_lines {
            text.push_str(line);
            text.push('\n');
        }
        text
    }

    pub fn is_written(&self, path: &Path) -> bool {
        std::fs::read_to_string(path).is_ok_and(|text| text == self.text())
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        if self.is_written(path) {
            return Ok(());
        }
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        std::fs::write(path, self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_quote_the_executable() {
        let entry = DesktopEntry {
            name: "Mutualzz",
            executable: Path::new("/opt/My Apps/100%/mutualzz"),
            argument: Some("%u"),
            extra_lines: &["NoDisplay=true"],
        };
        assert_eq!(
            entry.text(),
            "[Desktop Entry]\nType=Application\nName=Mutualzz\nExec=\"/opt/My Apps/100%%/mutualzz\" %u\nNoDisplay=true\n"
        );
        assert_eq!(quoted(Path::new("/a$b\\c")), "\"/a\\\\$b\\\\\\\\c\"");
    }

    #[test]
    fn entries_are_written_once() {
        let directory =
            std::env::temp_dir().join(format!("mutualzz-entry-{}", uuid::Uuid::new_v4()));
        let path = directory.join("nested/mutualzz.desktop");
        let entry = DesktopEntry {
            name: "Mutualzz",
            executable: Path::new("/usr/bin/mutualzz"),
            argument: None,
            extra_lines: &[],
        };
        assert!(!entry.is_written(&path));
        entry.write(&path).expect("written");
        assert!(entry.is_written(&path));
        std::fs::remove_dir_all(directory).expect("removed");
    }
}
