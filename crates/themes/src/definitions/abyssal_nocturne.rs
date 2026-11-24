use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const ABYSSAL_NOCTURNE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "abyssalNocturne",
    name: "Abyssal Nocturne",
    description: "Deep mysterious gradients with oceanic indigo hues.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ocean,
    colors: PartialSemanticColors {
        primary: Some("#2491c5"),
        neutral: Some("#8CA3B7"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#4A9DFF"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#07080A",
                percent: 0.0,
            },
            GradientStop {
                color: "#10141A",
                percent: 40.0,
            },
            GradientStop {
                color: "#14293A",
                percent: 70.0,
            },
            GradientStop {
                color: "#1B4A5F",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#15171A",
                percent: 0.0,
            },
            GradientStop {
                color: "#23232A",
                percent: 40.0,
            },
            GradientStop {
                color: "#26405A",
                percent: 80.0,
            },
            GradientStop {
                color: "#104259",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B6C3D1",
            accent: "#269BD2",
            muted: "#8593A3",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#2EA8D8"),
                neutral: Some("#A5B4C2"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#07080A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0D1115",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#081F2B",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#135269",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#15171A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23232A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2B3942",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#2E5160",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#CBD5DD"),
                    accent: Some("#2EA8D8"),
                    muted: Some("#97A9B8"),
                },
            },
        }),
        desktop: None,
    },
};
