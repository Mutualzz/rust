use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemePlatforms, ThemeTypographyColors,
};

pub const FOREST_DAY_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "forestDay",
    name: "Forest Day",
    description: "Sun-dappled glade with fresh leaf greens and soft morning mist.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Nature,
    colors: PartialSemanticColors {
        primary: Some("#2F8F5B"),
        neutral: Some("#6B8F7A"),
        background: Some("#F3F8F4"),
        surface: Some("#E6F0E9"),
        danger: Some("#B3261E"),
        warning: Some("#A66A12"),
        success: Some("#2F8F5B"),
        info: Some("#3A9B7A"),
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#142018",
            secondary: "#2E4036",
            accent: "#2F8F5B",
            muted: "#5A7264",
        },
    },
    platforms: ThemePlatforms {
        mobile: None,
        desktop: None,
    },
};
