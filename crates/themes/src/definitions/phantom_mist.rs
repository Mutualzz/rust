use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const PHANTOM_MIST_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "phantomMist",
    name: "Phantom Mist",
    description: "Ethereal misty gradients with deep ocean shadows.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        primary: Some("#3CA9C8"),
        neutral: Some("#8CA3B7"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#5CB8E6"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070709",
                percent: 0.0,
            },
            GradientStop {
                color: "#14181B",
                percent: 40.0,
            },
            GradientStop {
                color: "#1B2A32",
                percent: 70.0,
            },
            GradientStop {
                color: "#244251",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#15181B",
                percent: 0.0,
            },
            GradientStop {
                color: "#20272A",
                percent: 40.0,
            },
            GradientStop {
                color: "#2B3638",
                percent: 80.0,
            },
            GradientStop {
                color: "#16434F",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B6C3D1",
            accent: "#3CA9C8",
            muted: "#7C8B9C",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#4BB7D9"),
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
                        color: "#070709",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0D1113",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#0E1C21",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#255A71",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#15181B",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#20272A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2B3638",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#3F5560",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#C9D8E0"),
                    accent: Some("#4BB7D9"),
                    muted: Some("#97A9B8"),
                },
            },
        }),
        desktop: None,
    },
};
