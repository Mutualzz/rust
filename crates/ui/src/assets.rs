use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub const SHOW_PASSWORD_ICON: &str = "mutualzz-ui/icons/show-password.svg";
pub const HIDE_PASSWORD_ICON: &str = "mutualzz-ui/icons/hide-password.svg";
pub const SELECT_DROPDOWN_ICON: &str = "mutualzz-ui/icons/select-dropdown.svg";
pub const CHECKBOX_CHECK_ICON: &str = "mutualzz-ui/icons/checkbox-check.svg";
pub const RANDOM_COLOR_ICON: &str = "mutualzz-ui/icons/random-color.svg";
pub const NUMBER_INCREMENT_ICON: &str = "mutualzz-ui/icons/number-increment.svg";
pub const NUMBER_DECREMENT_ICON: &str = "mutualzz-ui/icons/number-decrement.svg";
pub const CHECKBOX_INDETERMINATE_ICON: &str = "mutualzz-ui/icons/checkbox-indeterminate.svg";
pub const CIRCULAR_PROGRESS_TRACK: &str = "mutualzz-ui/icons/circular-progress-track.svg";
pub const CIRCULAR_PROGRESS_ARC: &str = "mutualzz-ui/icons/circular-progress-arc.svg";

const EMBEDDED_ASSETS: [(&str, &[u8]); 10] = [
    (
        SHOW_PASSWORD_ICON,
        include_bytes!("../assets/icons/show-password.svg"),
    ),
    (
        HIDE_PASSWORD_ICON,
        include_bytes!("../assets/icons/hide-password.svg"),
    ),
    (
        SELECT_DROPDOWN_ICON,
        include_bytes!("../assets/icons/select-dropdown.svg"),
    ),
    (
        CHECKBOX_CHECK_ICON,
        include_bytes!("../assets/icons/checkbox-check.svg"),
    ),
    (
        RANDOM_COLOR_ICON,
        include_bytes!("../assets/icons/random-color.svg"),
    ),
    (
        NUMBER_INCREMENT_ICON,
        include_bytes!("../assets/icons/number-increment.svg"),
    ),
    (
        NUMBER_DECREMENT_ICON,
        include_bytes!("../assets/icons/number-decrement.svg"),
    ),
    (
        CHECKBOX_INDETERMINATE_ICON,
        include_bytes!("../assets/icons/checkbox-indeterminate.svg"),
    ),
    (
        CIRCULAR_PROGRESS_TRACK,
        include_bytes!("../assets/icons/circular-progress-track.svg"),
    ),
    (
        CIRCULAR_PROGRESS_ARC,
        include_bytes!("../assets/icons/circular-progress-arc.svg"),
    ),
];

pub struct UiAssets;

impl AssetSource for UiAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(EMBEDDED_ASSETS
            .iter()
            .find(|(asset_path, _)| *asset_path == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(EMBEDDED_ASSETS
            .iter()
            .filter(|(asset_path, _)| asset_path.starts_with(path))
            .map(|(asset_path, _)| SharedString::from(*asset_path))
            .collect())
    }
}
