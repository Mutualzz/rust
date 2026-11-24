use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const SPECTRAL_VEIL_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "spectralVeil",
    name: "Spectral Veil",
    description: "Ethereal soft-dark gradients with luminous blue highlights.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        primary: Some("#5A8FE6"),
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
                color: "#07080A",
                percent: 0.0,
            },
            GradientStop {
                color: "#14181E",
                percent: 40.0,
            },
            GradientStop {
                color: "#1B2636",
                percent: 70.0,
            },
            GradientStop {
                color: "#3A4F7A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#161822",
                percent: 0.0,
            },
            GradientStop {
                color: "#202633",
                percent: 40.0,
            },
            GradientStop {
                color: "#2A3A4B",
                percent: 80.0,
            },
            GradientStop {
                color: "#133B7D",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B8C4D2",
            accent: "#72A0EA",
            muted: "#93A0AE",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#6E9EF0"),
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
                        color: "#0D1116",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#0F1726",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#2B3B57",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#161822",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#202633",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2A3A4B",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#3F5B80",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#CBD5E8"),
                    accent: Some("#85ADF2"),
                    muted: Some("#9DAEBC"),
                },
            },
        }),
        desktop: None,
    },
};
