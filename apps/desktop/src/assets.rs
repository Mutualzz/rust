use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use mutualzz_ui::UiAssets;

pub const TOAST_CLOSE_ICON: &str = "mutualzz-desktop/icons/toast/close.svg";
pub const TOAST_ERROR_ICON: &str = "mutualzz-desktop/icons/toast/error.svg";
pub const TOAST_SUCCESS_ICON: &str = "mutualzz-desktop/icons/toast/success.svg";
pub const TOAST_INFO_ICON: &str = "mutualzz-desktop/icons/toast/info.svg";
pub const TOAST_WARNING_ICON: &str = "mutualzz-desktop/icons/toast/warning.svg";
pub const VOICE_SLASH_ICON: &str = "mutualzz-desktop/icons/voice/slash.svg";
pub const VOICE_PHONE_HANGUP_ICON: &str = "mutualzz-desktop/icons/voice/phone_hangup.svg";
pub const LIFEBUOY_DUOTONE_ICON: &str = "mutualzz-desktop/icons/support/lifebuoy_duotone.svg";

const EMBEDDED_ASSETS: [(&str, &[u8]); 8] = [
    (
        TOAST_CLOSE_ICON,
        include_bytes!("../assets/icons/toast/close.svg"),
    ),
    (
        TOAST_ERROR_ICON,
        include_bytes!("../assets/icons/toast/error.svg"),
    ),
    (
        TOAST_SUCCESS_ICON,
        include_bytes!("../assets/icons/toast/success.svg"),
    ),
    (
        TOAST_INFO_ICON,
        include_bytes!("../assets/icons/toast/info.svg"),
    ),
    (
        TOAST_WARNING_ICON,
        include_bytes!("../assets/icons/toast/warning.svg"),
    ),
    (
        VOICE_SLASH_ICON,
        include_bytes!("../assets/icons/voice/slash.svg"),
    ),
    (
        VOICE_PHONE_HANGUP_ICON,
        include_bytes!("../assets/icons/voice/phone_hangup.svg"),
    ),
    (
        LIFEBUOY_DUOTONE_ICON,
        include_bytes!("../assets/icons/support/lifebuoy_duotone.svg"),
    ),
];

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match EMBEDDED_ASSETS
            .iter()
            .find(|(asset_path, _)| *asset_path == path)
        {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(*bytes))),
            None => UiAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths: Vec<SharedString> = EMBEDDED_ASSETS
            .iter()
            .filter(|(asset_path, _)| asset_path.starts_with(path))
            .map(|(asset_path, _)| SharedString::from(*asset_path))
            .collect();
        paths.extend(UiAssets.list(path)?);
        Ok(paths)
    }
}
