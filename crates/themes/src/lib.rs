pub mod builders;
mod catalog;
pub mod definitions;
pub mod snapshots;
pub mod types;

pub use builders::{build_gradient_background, build_theme};
pub use catalog::build_built_in_themes;
pub use definitions::{
    BUILT_IN_THEME_DEFINITIONS, DARK_BUILT_IN_THEME_IDS, LIGHT_BUILT_IN_THEME_IDS,
    built_in_theme_definition_by_id,
};
pub use snapshots::{BUILT_IN_THEME_SNAPSHOTS, ThemeSnapshot};
pub use types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, ThemeCollection, ThemeDefinition,
    ThemePlatform, ThemeTypographyColors,
};

const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

pub fn theme_collection(theme_id: &str) -> Option<ThemeCollection> {
    if BASE_THEME_IDS.contains(&theme_id) {
        return Some(ThemeCollection::Classic);
    }
    built_in_theme_definition_by_id(theme_id).map(|definition| definition.collection)
}
