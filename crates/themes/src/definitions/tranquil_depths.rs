use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const TRANQUIL_DEPTHS_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "tranquilDepths",
    name: "Tranquil Depths",
    description: "Calm oceanic gradients with layered sea tones.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ocean,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F5FAF9",
                percent: 0.0,
            },
            GradientStop {
                color: "#EAF4F2",
                percent: 45.0,
            },
            GradientStop {
                color: "#CFE9E5",
                percent: 75.0,
            },
            GradientStop {
                color: "#67B49B",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#E9F4F1",
                percent: 0.0,
            },
            GradientStop {
                color: "#D3ECE7",
                percent: 45.0,
            },
            GradientStop {
                color: "#B2E0D6",
                percent: 75.0,
            },
            GradientStop {
                color: "#6FB99F",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#1F5C6D",
            muted: "#545458",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#2F8B72"),
                neutral: Some("#4A5555"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#205F4E"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#3CA9C8"),
                neutral: Some("#8CA3B7"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#3CA9C8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
