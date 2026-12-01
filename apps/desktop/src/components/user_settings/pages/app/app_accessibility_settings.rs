use gpui::{AnyElement, App, prelude::*};
use mutualzz_i18n::t;

use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceAction, AppearanceHandler, AppearanceValues, appearance_toggle,
};
use crate::components::user_settings::settings_field::settings_section;

pub fn app_accessibility_settings(
    values: &AppearanceValues,
    on_action: &AppearanceHandler,
    cx: &App,
) -> AnyElement {
    settings_section(
        &t("settings:accessibility.title"),
        vec![
            appearance_toggle(
                "reduced-motion",
                "settings:accessibility.reducedMotion",
                Some("settings:accessibility.reducedMotionDescription"),
                values.reduced_motion,
                AppearanceAction::SetReducedMotion,
                on_action,
                cx,
            ),
            appearance_toggle(
                "high-contrast",
                "settings:accessibility.highContrast",
                Some("settings:accessibility.highContrastDescription"),
                values.high_contrast,
                AppearanceAction::SetHighContrast,
                on_action,
                cx,
            ),
        ],
        cx,
    )
    .into_any_element()
}
