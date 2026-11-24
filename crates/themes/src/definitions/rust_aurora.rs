use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const RUST_AURORA_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "rustAurora",
    name: "Rust Aurora",
    description: "Warm industrial gradients with sunlit rust layers.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#FBF7F5",
                percent: 0.0,
            },
            GradientStop {
                color: "#F5EEE9",
                percent: 38.0,
            },
            GradientStop {
                color: "#ECD7C8",
                percent: 65.0,
            },
            GradientStop {
                color: "#C6744A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F1E9E5",
                percent: 0.0,
            },
            GradientStop {
                color: "#E6D9D1",
                percent: 45.0,
            },
            GradientStop {
                color: "#D2B9A8",
                percent: 75.0,
            },
            GradientStop {
                color: "#C07752",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#212121",
            accent: "#56371F",
            muted: "#3D3D41",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#A76B3C"),
                neutral: Some("#5A5142"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#FF9B5A"),
                neutral: Some("#B8A47A"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#FFB37A"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
