use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, ThemeCollection, ThemeDefinition,
    ThemeDefinitionTypography, ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const FOREST_DAY_GRADIENT_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "forestDayGradient",
    name: "Forest Day",
    description: "Sunlit leaf gradients washing from misty clearing into fresh canopy green.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Nature,
    colors: PartialSemanticColors {
        primary: Some("#2F8F5B"),
        neutral: Some("#6B8F7A"),
        danger: Some("#B3261E"),
        warning: Some("#A66A12"),
        success: Some("#2F8F5B"),
        info: Some("#3A9B7A"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F7FBF8",
                percent: 0.0,
            },
            GradientStop {
                color: "#EEF6F0",
                percent: 40.0,
            },
            GradientStop {
                color: "#D8ECDF",
                percent: 75.0,
            },
            GradientStop {
                color: "#8FCBAA",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#EEF6F0",
                percent: 0.0,
            },
            GradientStop {
                color: "#D8ECDF",
                percent: 40.0,
            },
            GradientStop {
                color: "#B5DCC4",
                percent: 75.0,
            },
            GradientStop {
                color: "#85D7AB",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#142018",
            secondary: "#2E4036",
            accent: "#26744A",
            muted: "#546B5E",
        },
    },
    platforms: ThemePlatforms {
        mobile: None,
        desktop: None,
    },
};
