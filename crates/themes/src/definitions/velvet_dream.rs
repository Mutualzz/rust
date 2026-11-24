use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const VELVET_DREAM_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "velvetDream",
    name: "Velvet Dream",
    description: "Dramatic vintage gradients with rich violet-to-rose fades.",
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
                color: "#F7F5F7",
                percent: 0.0,
            },
            GradientStop {
                color: "#F1EDF3",
                percent: 38.0,
            },
            GradientStop {
                color: "#E3D2E2",
                percent: 65.0,
            },
            GradientStop {
                color: "#C26B89",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F0E9EE",
                percent: 0.0,
            },
            GradientStop {
                color: "#E6DAE4",
                percent: 45.0,
            },
            GradientStop {
                color: "#D0B2C5",
                percent: 75.0,
            },
            GradientStop {
                color: "#B86F88",
                percent: 92.0,
            },
            GradientStop {
                color: "#C19FEA",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#1B1B1B",
            accent: "#4C1D86",
            muted: "#3A3A3D",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#B25574"),
                neutral: Some("#5A4652"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#5C293A"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#A06DDF"),
                neutral: Some("#B3A3D6"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#A06DDF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
