use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const STEEL_SHADOW_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "steelShadow",
    name: "Steel Shadow",
    description: "Sharp dystopian gradients with cold steel blues.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        primary: Some("#7C8B9C"),
        neutral: Some("#A0A0AA"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#7CA7E6"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#07080A",
                percent: 0.0,
            },
            GradientStop {
                color: "#181B1F",
                percent: 40.0,
            },
            GradientStop {
                color: "#232A36",
                percent: 70.0,
            },
            GradientStop {
                color: "#4A5A6B",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#1C2232",
                percent: 0.0,
            },
            GradientStop {
                color: "#23283A",
                percent: 40.0,
            },
            GradientStop {
                color: "#2E3350",
                percent: 80.0,
            },
            GradientStop {
                color: "#454F5B",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#C7D1DC",
            accent: "#A2ACB9",
            muted: "#ABABB4",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#98A0D6"),
                neutral: Some("#B0B0B8"),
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
                        color: "#0F1115",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#111423",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#354A66",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#1C2232",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23283A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2E3350",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#445273",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#D0D0D4"),
                    accent: Some("#98A0D6"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: None,
    },
};
