pub mod download;

use std::time::Duration;

use anyhow::{Result, bail};
use serde::Deserialize;

use crate::client_version::is_newer_version;
use crate::rest::USER_AGENT;

pub const LATEST_RUST_JSON_URL: &str = "https://proxy.mutualzz.com/releases/rust/latest-rust.json";

const MANIFEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformAsset {
    #[serde(default)]
    pub package_url: Option<String>,
    #[serde(default)]
    pub package_sha256: Option<String>,
    #[serde(default)]
    pub updater_version: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct WindowsAssets {
    #[serde(default)]
    pub x64: Option<PlatformAsset>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct MacAssets {
    #[serde(default)]
    pub universal: Option<PlatformAsset>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LinuxAssets {
    #[serde(default)]
    pub debian: Option<PlatformAsset>,
    #[serde(default)]
    pub appimage: Option<PlatformAsset>,
    #[serde(default)]
    pub rpm: Option<PlatformAsset>,
    #[serde(default)]
    pub pacman: Option<PlatformAsset>,
}

impl LinuxAssets {
    fn by_package_key(&self, package_key: &str) -> Option<&PlatformAsset> {
        match package_key {
            "debian" => self.debian.as_ref(),
            "appimage" => self.appimage.as_ref(),
            "rpm" => self.rpm.as_ref(),
            "pacman" => self.pacman.as_ref(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct LatestManifest {
    pub version: String,
    #[serde(default)]
    pub win: Option<WindowsAssets>,
    #[serde(default)]
    pub osx: Option<MacAssets>,
    #[serde(default)]
    pub linux: Option<LinuxAssets>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdatePlatform<'a> {
    Windows,
    Mac,
    Linux { package_key: &'a str },
}

impl LatestManifest {
    pub fn asset_for(&self, platform: UpdatePlatform) -> Option<&PlatformAsset> {
        match platform {
            UpdatePlatform::Windows => self.win.as_ref()?.x64.as_ref(),
            UpdatePlatform::Mac => self.osx.as_ref()?.universal.as_ref(),
            UpdatePlatform::Linux { package_key } => {
                let linux = self.linux.as_ref()?;
                linux
                    .by_package_key(package_key)
                    .or(linux.appimage.as_ref())
                    .or(linux.debian.as_ref())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadTarget {
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate,
    Available {
        version: String,
        target: DownloadTarget,
        updater_version: Option<String>,
    },
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|trimmed| !trimmed.is_empty())
}

fn download_target(asset: &PlatformAsset) -> Result<DownloadTarget> {
    let (Some(url), Some(sha256)) = (
        non_empty(asset.package_url.as_deref()),
        non_empty(asset.package_sha256.as_deref()),
    ) else {
        bail!("No package for current platform");
    };
    Ok(DownloadTarget {
        url: url.to_owned(),
        sha256: sha256.to_owned(),
    })
}

fn is_updater_stale(asset: &PlatformAsset, installed_updater_version: Option<&str>) -> bool {
    let Some(required) = non_empty(asset.updater_version.as_deref()) else {
        return false;
    };
    match non_empty(installed_updater_version) {
        Some(installed) => is_newer_version(required, installed),
        None => true,
    }
}

pub fn evaluate(
    manifest: &LatestManifest,
    platform: UpdatePlatform,
    installed_app_version: &str,
    installed_updater_version: Option<&str>,
) -> Result<UpdateCheck> {
    let asset = manifest.asset_for(platform);

    if !is_newer_version(&manifest.version, installed_app_version) {
        if is_newer_version(installed_app_version, &manifest.version) {
            return Ok(UpdateCheck::UpToDate);
        }
        let Some(asset) = asset.filter(|asset| is_updater_stale(asset, installed_updater_version))
        else {
            return Ok(UpdateCheck::UpToDate);
        };
        return Ok(UpdateCheck::Available {
            version: manifest.version.clone(),
            target: download_target(asset)?,
            updater_version: asset.updater_version.clone(),
        });
    }

    let Some(asset) = asset else {
        bail!("No asset for current platform");
    };
    Ok(UpdateCheck::Available {
        version: manifest.version.clone(),
        target: download_target(asset)?,
        updater_version: asset.updater_version.clone(),
    })
}

fn manifest_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("MUTUALZZ_UPDATE_MANIFEST_URL") {
        return url;
    }
    LATEST_RUST_JSON_URL.to_owned()
}

pub async fn fetch_manifest() -> Result<LatestManifest> {
    let response = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(MANIFEST_TIMEOUT)
        .build()?
        .get(manifest_url())
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await?;
    if !response.status().is_success() {
        bail!("HTTP {}", response.status().as_u16());
    }
    Ok(response.json().await?)
}

#[cfg(test)]
mod tests {
    use super::{DownloadTarget, LatestManifest, UpdateCheck, UpdatePlatform, evaluate};

    fn manifest(version: &str, updater_version: &str) -> LatestManifest {
        let asset = |name: &str| {
            serde_json::json!({
                "url": format!("https://proxy.mutualzz.com/releases/rust/{name}"),
                "sha256": "setup-hash",
                "packageUrl": format!("https://proxy.mutualzz.com/releases/rust/{name}.zip"),
                "packageSha256": format!("{name}-hash"),
                "updaterVersion": updater_version
            })
        };
        serde_json::from_value(serde_json::json!({
            "version": version,
            "win": { "x64": asset("win") },
            "osx": { "universal": asset("mac") },
            "linux": {
                "debian": asset("linux"),
                "appimage": asset("linux"),
                "rpm": asset("linux"),
                "pacman": asset("linux")
            }
        }))
        .unwrap()
    }

    fn available(name: &str, version: &str, updater_version: &str) -> UpdateCheck {
        UpdateCheck::Available {
            version: version.to_owned(),
            target: DownloadTarget {
                url: format!("https://proxy.mutualzz.com/releases/rust/{name}.zip"),
                sha256: format!("{name}-hash"),
            },
            updater_version: Some(updater_version.to_owned()),
        }
    }

    #[test]
    fn newer_version_picks_the_platform_package() {
        let latest = manifest("7.0.1", "3.0.0");
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.0", Some("3.0.0")).unwrap(),
            available("win", "7.0.1", "3.0.0")
        );
        assert_eq!(
            evaluate(
                &latest,
                UpdatePlatform::Linux {
                    package_key: "pacman"
                },
                "7.0.0",
                Some("3.0.0")
            )
            .unwrap(),
            available("linux", "7.0.1", "3.0.0")
        );
    }

    #[test]
    fn same_version_with_current_updater_is_up_to_date() {
        let latest = manifest("7.0.0", "3.0.0");
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Mac, "7.0.0", Some("3.0.0")).unwrap(),
            UpdateCheck::UpToDate
        );
    }

    #[test]
    fn older_installed_updater_forces_the_package_again() {
        let latest = manifest("7.0.0", "3.0.1");
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.0", Some("3.0.0")).unwrap(),
            available("win", "7.0.0", "3.0.1")
        );
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.0", None).unwrap(),
            available("win", "7.0.0", "3.0.1")
        );
    }

    #[test]
    fn newer_installed_updater_is_not_downgraded() {
        let latest = manifest("7.0.0", "3.0.0");
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.0", Some("3.0.2")).unwrap(),
            UpdateCheck::UpToDate
        );
    }

    #[test]
    fn stale_updater_never_installs_an_older_app() {
        let latest = manifest("7.0.0", "3.0.1");
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.1", Some("3.0.0")).unwrap(),
            UpdateCheck::UpToDate
        );
        assert_eq!(
            evaluate(&latest, UpdatePlatform::Windows, "7.0.1", None).unwrap(),
            UpdateCheck::UpToDate
        );
    }

    #[test]
    fn unknown_linux_package_falls_back_to_appimage() {
        let latest = manifest("7.0.1", "3.0.0");
        assert_eq!(
            evaluate(
                &latest,
                UpdatePlatform::Linux {
                    package_key: "flatpak"
                },
                "7.0.0",
                Some("3.0.0")
            )
            .unwrap(),
            available("linux", "7.0.1", "3.0.0")
        );
    }

    #[test]
    fn missing_platform_or_hash_is_an_error() {
        let without_windows: LatestManifest =
            serde_json::from_value(serde_json::json!({ "version": "7.0.1" })).unwrap();
        assert!(evaluate(&without_windows, UpdatePlatform::Windows, "7.0.0", None).is_err());

        let empty_hash: LatestManifest = serde_json::from_value(serde_json::json!({
            "version": "7.0.1",
            "win": { "x64": { "packageUrl": "https://proxy.mutualzz.com/releases/rust/win.zip", "packageSha256": "" } }
        }))
        .unwrap();
        assert!(evaluate(&empty_hash, UpdatePlatform::Windows, "7.0.0", None).is_err());
    }

    #[test]
    fn null_fields_parse_as_missing() {
        let latest: LatestManifest = serde_json::from_value(serde_json::json!({
            "version": "7.0.1",
            "win": { "x64": { "packageUrl": null, "packageSha256": null, "updaterVersion": null } },
            "osx": null
        }))
        .unwrap();
        assert!(latest.asset_for(UpdatePlatform::Mac).is_none());
        assert!(evaluate(&latest, UpdatePlatform::Windows, "7.0.0", None).is_err());
    }
}
