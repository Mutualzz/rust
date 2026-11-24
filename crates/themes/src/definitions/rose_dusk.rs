use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const ROSE_DUSK_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "roseDusk",
    name: "Rose Dusk",
    description: "Romantic soft gradients shifting from blush to deep rose.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Romance,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F9F6F7",
                percent: 0.0,
            },
            GradientStop {
                color: "#F3EDF0",
                percent: 45.0,
            },
            GradientStop {
                color: "#F0D6DE",
                percent: 75.0,
            },
            GradientStop {
                color: "#E37586",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F2EBEE",
                percent: 0.0,
            },
            GradientStop {
                color: "#EAD7DB",
                percent: 45.0,
            },
            GradientStop {
                color: "#DFB7C2",
                percent: 75.0,
            },
            GradientStop {
                color: "#D36A7D",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#232323",
            accent: "#7F0C2A",
            muted: "#3F3F42",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#C14A63"),
                neutral: Some("#5A4652"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#6E2635"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#F48CA7"),
                neutral: Some("#CDAFB9"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#F48CA7"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
