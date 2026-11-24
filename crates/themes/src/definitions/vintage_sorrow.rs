use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const VINTAGE_SORROW_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "vintageSorrow",
    name: "Vintage Sorrow",
    description: "Dramatic vintage gradients with melancholic rose transitions.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Romance,
    colors: PartialSemanticColors {
        primary: Some("#F48CA7"),
        neutral: Some("#CDAFB9"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#FF95AB"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070609",
                percent: 0.0,
            },
            GradientStop {
                color: "#181014",
                percent: 40.0,
            },
            GradientStop {
                color: "#2C1720",
                percent: 70.0,
            },
            GradientStop {
                color: "#7A3A4B",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#19161A",
                percent: 0.0,
            },
            GradientStop {
                color: "#20161A",
                percent: 40.0,
            },
            GradientStop {
                color: "#3C2430",
                percent: 80.0,
            },
            GradientStop {
                color: "#8B0D2E",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#E1B7C8",
            accent: "#F48CA7",
            muted: "#B197A1",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#FF95AB"),
                neutral: Some("#D9C0CC"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#070609",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0F0D11",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2A1720",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#8B4B5A",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#19161A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#20161A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#3C2430",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#7A4B57",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#EDD2DB"),
                    accent: Some("#FF95AB"),
                    muted: Some("#CDAFB9"),
                },
            },
        }),
        desktop: None,
    },
};
