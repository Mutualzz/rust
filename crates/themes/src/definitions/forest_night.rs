use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemePlatforms, ThemeTypographyColors,
};

pub const FOREST_NIGHT_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "forestNight",
    name: "Forest Night",
    description: "Deep woodland hush with mossy greens and moonlit canopy shadows.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Nature,
    colors: PartialSemanticColors {
        primary: Some("#6BCB8A"),
        neutral: Some("#8FAE9A"),
        background: Some("#0C1410"),
        surface: Some("#16241C"),
        danger: Some("#FF6B6B"),
        warning: Some("#E8C06A"),
        success: Some("#6BCB8A"),
        info: Some("#5AB8A0"),
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#EAF5EE",
            secondary: "#B8D4C4",
            accent: "#6BCB8A",
            muted: "#7A9A88",
        },
    },
    platforms: ThemePlatforms {
        mobile: None,
        desktop: None,
    },
};
