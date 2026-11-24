use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const BLOOD_MOON_SERENADE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "bloodMoonSerenade",
    name: "Blood Moon Serenade",
    description: "Crimson gradients blending romance and tragic dusk.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Romance,
    colors: PartialSemanticColors {
        primary: Some("#F45A6A"),
        neutral: Some("#B89CA9"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#F47B94"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070608",
                percent: 0.0,
            },
            GradientStop {
                color: "#181014",
                percent: 40.0,
            },
            GradientStop {
                color: "#2C1620",
                percent: 70.0,
            },
            GradientStop {
                color: "#7A2B3A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#140F12",
                percent: 0.0,
            },
            GradientStop {
                color: "#24171C",
                percent: 40.0,
            },
            GradientStop {
                color: "#3A1E2A",
                percent: 80.0,
            },
            GradientStop {
                color: "#8F0A17",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#E8B7C1",
            accent: "#F56473",
            muted: "#A98C98",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#FF6F84"),
                neutral: Some("#C7AFC0"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#070608",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0D0D10",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#160F12",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#8B2F3C",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#140F12",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#24171C",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#312126",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#7A3945",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#F0C8CF"),
                    accent: Some("#FF6F84"),
                    muted: Some("#BFA8B4"),
                },
            },
        }),
        desktop: None,
    },
};
