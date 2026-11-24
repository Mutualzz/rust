use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const MYSTIC_AURORA_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "mysticAurora",
    name: "Mystic Aurora",
    description: "Magical morning gradients with fresh green highlights.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Arcane,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#FBF8F6",
                percent: 0.0,
            },
            GradientStop {
                color: "#F5F2EE",
                percent: 45.0,
            },
            GradientStop {
                color: "#E9F4EA",
                percent: 75.0,
            },
            GradientStop {
                color: "#A7E1C9",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F2EEE9",
                percent: 0.0,
            },
            GradientStop {
                color: "#E6EFE9",
                percent: 45.0,
            },
            GradientStop {
                color: "#CFEAE0",
                percent: 75.0,
            },
            GradientStop {
                color: "#85CDB6",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#2A735C",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#2B9E84"),
                neutral: Some("#5A4A3A"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#FBF8F6",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#F5F2EE",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#E9F4EA",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#7FD1B9",
                        percent: 100.0,
                    },
                ]),
                surface: None,
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#207461"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#4DBE9A"),
                neutral: Some("#7CA88A"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#A7E1C9"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
