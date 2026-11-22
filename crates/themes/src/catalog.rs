use mutualzz_ui_core::{Theme, base_dark_theme, base_light_theme};

use crate::builders::build_theme;
use crate::definitions::{
    DARK_BUILT_IN_THEME_IDS, LIGHT_BUILT_IN_THEME_IDS, built_in_theme_definition_by_id,
};
use crate::types::ThemePlatform;

pub fn build_built_in_themes(platform: ThemePlatform) -> Vec<Theme> {
    let mut dark_themes = vec![base_dark_theme()];
    for id in DARK_BUILT_IN_THEME_IDS {
        let Some(definition) = built_in_theme_definition_by_id(id) else {
            continue;
        };
        dark_themes.push(build_theme(definition, platform));
    }

    let mut light_themes = Vec::new();
    for id in LIGHT_BUILT_IN_THEME_IDS {
        if *id == "baseLight" {
            light_themes.push(base_light_theme());
            continue;
        }
        let Some(definition) = built_in_theme_definition_by_id(id) else {
            continue;
        };
        light_themes.push(build_theme(definition, platform));
    }

    dark_themes.extend(light_themes);
    dark_themes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_the_electron_order() {
        let themes = build_built_in_themes(ThemePlatform::Desktop);
        let ids: Vec<&str> = themes.iter().map(|theme| theme.id.as_ref()).collect();
        assert_eq!(ids.first(), Some(&"baseDark"));
        assert!(ids.contains(&"baseLight"));
        assert_eq!(ids.len(), 50);
    }

    #[test]
    fn theme_ids_are_unique() {
        let themes = build_built_in_themes(ThemePlatform::Desktop);
        let mut ids: Vec<&str> = themes.iter().map(|theme| theme.id.as_ref()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }

    #[test]
    fn every_theme_has_the_full_shadow_scale() {
        for theme in &build_built_in_themes(ThemePlatform::Desktop) {
            assert_eq!(theme.shadows.len(), 25, "{}", theme.id);
            assert!(theme.shadow(0).is_empty());
            assert_eq!(theme.shadow(1).len(), 3);
        }
    }
}
