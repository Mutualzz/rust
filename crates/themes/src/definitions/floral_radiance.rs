use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const FLORAL_RADIANCE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "floralRadiance",
    name: "Floral Radiance",
    description: "Floral radiant gradients with warm golden undertones.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Nature,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#FBFCF9",
                percent: 0.0,
            },
            GradientStop {
                color: "#F4F7F2",
                percent: 45.0,
            },
            GradientStop {
                color: "#F6E5B8",
                percent: 75.0,
            },
            GradientStop {
                color: "#F0D27A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F6F7EE",
                percent: 0.0,
            },
            GradientStop {
                color: "#EAEFD9",
                percent: 45.0,
            },
            GradientStop {
                color: "#E0D8B4",
                percent: 75.0,
            },
            GradientStop {
                color: "#D6B56A",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#7E5D1A",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#C08A2A"),
                neutral: Some("#5A5842"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#FBFCF9",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#F4F7F2",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#EEF5EA",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#F0D27A",
                        percent: 100.0,
                    },
                ]),
                surface: None,
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#7F5B1C"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#D6A23A"),
                neutral: Some("#A89A62"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#F0D27A"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
