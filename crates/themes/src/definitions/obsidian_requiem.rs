use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const OBSIDIAN_REQUIEM_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "obsidianRequiem",
    name: "Obsidian Requiem",
    description: "Intense obsidian gradients with brooding violet undertones.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Gothic,
    colors: PartialSemanticColors {
        danger: Some("#E04B5A"),
        warning: Some("#D1A24A"),
        success: Some("#4FAF7A"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070608",
                percent: 0.0,
            },
            GradientStop {
                color: "#18141F",
                percent: 40.0,
            },
            GradientStop {
                color: "#241C3A",
                percent: 70.0,
            },
            GradientStop {
                color: "#3C2B5C",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#16141A",
                percent: 0.0,
            },
            GradientStop {
                color: "#23232C",
                percent: 40.0,
            },
            GradientStop {
                color: "#2C2A38",
                percent: 80.0,
            },
            GradientStop {
                color: "#3621BA",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B6B8C8",
            accent: "#9081E9",
            muted: "#8B8CA8",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#8365E2"),
                neutral: Some("#9AA0AE"),
                info: Some("#4A78D8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#070608",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0C0B10",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#16121F",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#2B2540",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#16141A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23232C",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2C2A38",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#4A3962",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#C7C9D2"),
                    accent: Some("#967DE6"),
                    muted: Some("#9AA0AE"),
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#6D5AE2"),
                neutral: Some("#8B8CA8"),
                info: Some("#6C8CFF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
