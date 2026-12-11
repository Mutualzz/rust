use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use gpui::App;

use mutualzz_client::updater::download::{DownloadProgress, download_package};
use mutualzz_client::updater::{
    DownloadTarget, UpdateCheck, UpdatePlatform, evaluate, fetch_manifest,
};

const LAUNCH_COUNT_FILE: &str = "rust-launch-count";
const COUNTED_LAUNCH_FLAG: &str = "--counted-launch";
const PENDING_RUNTIME_FILE: &str = "pending-runtime.json";
const RUNTIME_FILE: &str = "runtime.txt";
const LAUNCHED_BY_UPDATER_VARIABLE: &str = "MUTUALZZ_LAUNCHED_BY_UPDATER";
const HEALTHY_LAUNCH_DELAY: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxPackage {
    AppImage,
    Debian,
    Rpm,
    Pacman,
}

impl LinuxPackage {
    pub fn manifest_key(self) -> &'static str {
        match self {
            Self::AppImage => "appimage",
            Self::Debian => "debian",
            Self::Rpm => "rpm",
            Self::Pacman => "pacman",
        }
    }
}

const ARCH_IDS: [&str; 9] = [
    "arch",
    "archarm",
    "manjaro",
    "endeavouros",
    "garuda",
    "cachyos",
    "artix",
    "archcraft",
    "arcolinux",
];

const RPM_IDS: [&str; 12] = [
    "fedora",
    "rhel",
    "centos",
    "rocky",
    "almalinux",
    "ol",
    "opensuse",
    "opensuse-tumbleweed",
    "opensuse-leap",
    "sles",
    "mageia",
    "nobara",
];

const RPM_FAMILY_TOKENS: [&str; 4] = ["fedora", "rhel", "centos", "suse"];

const DEBIAN_IDS: [&str; 10] = [
    "debian",
    "ubuntu",
    "linuxmint",
    "pop",
    "elementary",
    "zorin",
    "kali",
    "raspbian",
    "neon",
    "tails",
];

pub fn updater_data_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|directory| directory.join("Mutualzz"))
}

fn launch_count_path() -> Option<PathBuf> {
    updater_data_dir().map(|directory| directory.join(LAUNCH_COUNT_FILE))
}

fn clear_launch_count() {
    if let Some(path) = launch_count_path() {
        let _ = std::fs::remove_file(path);
    }
}

pub fn is_counted_launch(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == COUNTED_LAUNCH_FLAG)
}

pub fn undo_launch_count() {
    let Some(path) = launch_count_path() else {
        return;
    };
    let Some(launch_count) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|contents| contents.trim().parse::<u32>().ok())
    else {
        return;
    };
    if launch_count <= 1 {
        let _ = std::fs::remove_file(path);
    } else {
        let temporary = path.with_extension("tmp");
        if std::fs::write(&temporary, (launch_count - 1).to_string()).is_ok() {
            let _ = std::fs::rename(&temporary, &path);
        }
    }
}

pub fn report_healthy_launch(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(HEALTHY_LAUNCH_DELAY).await;
        clear_launch_count();
    })
    .detach();
    cx.on_app_quit(|_cx| {
        clear_launch_count();
        async {}
    })
    .detach();
}

#[derive(serde::Serialize)]
struct PendingRuntimeUpdate<'a> {
    runtime: &'static str,
    action: &'static str,
    version: &'a str,
    artifact: &'a str,
    updater_version: Option<&'a str>,
    pid: u32,
}

pub fn restart_for_update(
    update_path: &Path,
    version: &str,
    updater_version: Option<&str>,
) -> anyhow::Result<()> {
    let packages_dir =
        packages_dir().ok_or_else(|| anyhow::anyhow!("No data folder for updates"))?;
    if update_path.parent() != Some(packages_dir.as_path()) || !update_path.is_file() {
        anyhow::bail!("Update file is not in the updates folder");
    }
    let artifact = update_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| anyhow::anyhow!("Update file has no usable name"))?;
    let updater = updater_path()
        .filter(|path| path.is_file())
        .ok_or_else(|| anyhow::anyhow!("Updater binary not found"))?;
    let pending_path = write_pending_runtime(&PendingRuntimeUpdate {
        runtime: "rust",
        action: "update",
        version,
        artifact,
        updater_version,
        pid: std::process::id(),
    })?;
    if let Err(error) = spawn_detached(&updater, &[]) {
        let _ = std::fs::remove_file(&pending_path);
        return Err(anyhow::anyhow!(
            "Could not start the updater {}: {error}",
            updater.display()
        ));
    }
    Ok(())
}

pub fn write_data_file(file_name: &str, contents: &[u8]) -> anyhow::Result<PathBuf> {
    let data_dir = updater_data_dir().ok_or_else(|| anyhow::anyhow!("No data folder"))?;
    std::fs::create_dir_all(&data_dir)?;
    let path = data_dir.join(file_name);
    let temporary = data_dir.join(format!("{file_name}.tmp"));
    std::fs::write(&temporary, contents)?;
    std::fs::rename(&temporary, &path)?;
    Ok(path)
}

pub fn write_pending_runtime(pending: &impl serde::Serialize) -> anyhow::Result<PathBuf> {
    write_data_file(PENDING_RUNTIME_FILE, &serde_json::to_vec(pending)?)
}

pub fn take_launched_by_updater() -> bool {
    let launched_by_updater = std::env::var_os(LAUNCHED_BY_UPDATER_VARIABLE).is_some();
    unsafe { std::env::remove_var(LAUNCHED_BY_UPDATER_VARIABLE) };
    launched_by_updater
}

fn active_runtime_is_rust() -> bool {
    updater_data_dir()
        .and_then(|directory| std::fs::read_to_string(directory.join(RUNTIME_FILE)).ok())
        .is_some_and(|contents| contents.trim().eq_ignore_ascii_case("rust"))
}

fn has_pending_switch_to_electron() -> bool {
    updater_data_dir()
        .and_then(|directory| std::fs::read_to_string(directory.join(PENDING_RUNTIME_FILE)).ok())
        .and_then(|contents| serde_json::from_str::<serde_json::Value>(&contents).ok())
        .is_some_and(|pending| pending["runtime"] == "electron")
}

pub fn should_hand_off_to_updater(launched_by_updater: bool) -> bool {
    if cfg!(debug_assertions) || launched_by_updater {
        return false;
    }
    if active_runtime_is_rust() && !has_pending_switch_to_electron() {
        return false;
    }
    updater_path().is_some_and(|path| path.is_file())
}

pub fn hand_off_to_updater(links: &[String]) -> bool {
    let Some(updater) = updater_path() else {
        return false;
    };
    spawn_detached(&updater, links)
        .inspect_err(|error| eprintln!("could not hand off to the updater: {error}"))
        .is_ok()
}

#[cfg(windows)]
pub fn spawn_detached(program: &Path, arguments: &[String]) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let spawn = |flags: u32| {
        Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    spawn(CREATE_BREAKAWAY_FROM_JOB | CREATE_NEW_PROCESS_GROUP)
        .or_else(|_| spawn(CREATE_NEW_PROCESS_GROUP))
        .map(drop)
}

#[cfg(target_os = "macos")]
pub fn spawn_detached(program: &Path, arguments: &[String]) -> std::io::Result<()> {
    let bundle = program
        .ancestors()
        .nth(3)
        .filter(|bundle| {
            bundle
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{} is not inside an app bundle", program.display()),
            )
        })?;
    let status = Command::new("/usr/bin/open")
        .arg("-n")
        .arg(bundle)
        .arg("--args")
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "open {} failed: {status}",
            bundle.display()
        )))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn spawn_detached(program: &Path, arguments: &[String]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

pub fn packages_dir() -> Option<PathBuf> {
    updater_data_dir().map(|directory| directory.join("packages").join("rust"))
}

fn executable_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

fn resources_dir() -> Option<PathBuf> {
    let executable_dir = executable_dir()?;
    if cfg!(target_os = "macos") {
        return executable_dir
            .parent()
            .map(|contents_dir| contents_dir.join("Resources"));
    }
    Some(executable_dir.join("resources"))
}

#[cfg(windows)]
pub fn updater_path() -> Option<PathBuf> {
    if let Some(data_root_updater) = updater_data_dir()
        .map(|directory| directory.join("Update.exe"))
        .filter(|path| path.is_file())
    {
        return Some(data_root_updater);
    }

    let executable_dir = executable_dir()?;
    let update_exe = executable_dir.join("Update.exe");
    if update_exe.is_file() {
        return Some(update_exe);
    }
    Some(executable_dir.join("updater.exe"))
}

#[cfg(target_os = "macos")]
pub fn updater_path() -> Option<PathBuf> {
    executable_dir().map(|directory| directory.join("Mutualzz"))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn updater_path() -> Option<PathBuf> {
    executable_dir().map(|directory| directory.join("updater"))
}

fn read_version_file(path: &Path) -> Option<String> {
    let version = std::fs::read_to_string(path).ok()?.trim().to_owned();
    (!version.is_empty()).then_some(version)
}

pub fn installed_app_version() -> String {
    updater_data_dir()
        .and_then(|directory| read_version_file(&directory.join("rust-version.txt")))
        .or_else(|| {
            resources_dir()
                .and_then(|directory| read_version_file(&directory.join("app-version.txt")))
        })
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned())
}

pub fn installed_updater_version() -> Option<String> {
    let recorded = updater_data_dir()
        .and_then(|directory| read_version_file(&directory.join("updater-version.txt")));
    let bundled = resources_dir()
        .and_then(|directory| read_version_file(&directory.join("updater-runtime-version.txt")));
    if cfg!(windows) {
        recorded.or(bundled)
    } else {
        bundled.or(recorded)
    }
}

pub fn update_platform() -> UpdatePlatform<'static> {
    if cfg!(windows) {
        UpdatePlatform::Windows
    } else if cfg!(target_os = "macos") {
        UpdatePlatform::Mac
    } else {
        UpdatePlatform::Linux {
            package_key: detect_linux_package().manifest_key(),
        }
    }
}

pub async fn check_for_update() -> anyhow::Result<UpdateCheck> {
    let manifest = fetch_manifest().await?;
    evaluate(
        &manifest,
        update_platform(),
        &installed_app_version(),
        installed_updater_version().as_deref(),
    )
}

pub async fn download_update(
    target: &DownloadTarget,
    version: &str,
    on_progress: impl FnMut(DownloadProgress) + Send,
) -> anyhow::Result<PathBuf> {
    let packages_dir =
        packages_dir().ok_or_else(|| anyhow::anyhow!("No data folder for updates"))?;
    download_package(target, version, &packages_dir, on_progress).await
}

pub fn detect_linux_package() -> LinuxPackage {
    if !cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some() {
        return LinuxPackage::AppImage;
    }
    let Ok(os_release) = std::fs::read_to_string("/etc/os-release") else {
        return LinuxPackage::AppImage;
    };
    linux_package_from_os_release(&os_release)
}

fn linux_package_from_os_release(os_release: &str) -> LinuxPackage {
    let mut distro_id = String::new();
    let mut distro_id_like = String::new();
    for line in os_release.lines() {
        if let Some(value) = line.strip_prefix("ID=") {
            distro_id = value.replace('"', "").to_lowercase();
        }
        if let Some(value) = line.strip_prefix("ID_LIKE=") {
            distro_id_like = value.replace('"', "").to_lowercase();
        }
    }

    let haystack = format!("{distro_id} {distro_id_like}");

    if ARCH_IDS.contains(&distro_id.as_str()) || haystack.contains("arch") {
        return LinuxPackage::Pacman;
    }

    if RPM_IDS.contains(&distro_id.as_str())
        || haystack
            .split_whitespace()
            .any(|token| RPM_FAMILY_TOKENS.contains(&token))
    {
        return LinuxPackage::Rpm;
    }

    if DEBIAN_IDS.contains(&distro_id.as_str())
        || haystack.contains("debian")
        || haystack.contains("ubuntu")
    {
        return LinuxPackage::Debian;
    }

    LinuxPackage::AppImage
}

#[cfg(test)]
mod tests {
    use super::{LinuxPackage, PendingRuntimeUpdate, linux_package_from_os_release};

    #[test]
    fn pending_update_matches_the_bootstrapper_format() {
        let pending = PendingRuntimeUpdate {
            runtime: "rust",
            action: "update",
            version: "7.1.0",
            artifact: "mutualzz-7.1.0.zip",
            updater_version: None,
            pid: 42,
        };
        let json: serde_json::Value = serde_json::to_value(&pending).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "runtime": "rust",
                "action": "update",
                "version": "7.1.0",
                "artifact": "mutualzz-7.1.0.zip",
                "updater_version": null,
                "pid": 42
            })
        );
    }

    #[test]
    fn detects_arch_family() {
        let os_release = "NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n";
        assert_eq!(
            linux_package_from_os_release(os_release),
            LinuxPackage::Pacman
        );
    }

    #[test]
    fn detects_rpm_family_through_id_like() {
        let os_release = "ID=\"bazzite\"\nID_LIKE=\"fedora\"\n";
        assert_eq!(linux_package_from_os_release(os_release), LinuxPackage::Rpm);
    }

    #[test]
    fn detects_debian_family_through_id_like() {
        let os_release = "ID=pop\nID_LIKE=\"ubuntu debian\"\n";
        assert_eq!(
            linux_package_from_os_release(os_release),
            LinuxPackage::Debian
        );
    }

    #[test]
    fn unknown_distro_falls_back_to_appimage() {
        let os_release = "ID=nixos\n";
        assert_eq!(
            linux_package_from_os_release(os_release),
            LinuxPackage::AppImage
        );
    }
}
