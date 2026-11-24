use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const RUST_REQUIEM_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "rustRequiem",
    name: "Rust Requiem",
    description: "Grunge industrial gradients with warm oxidized layers.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        primary: Some("#FF9B5A"),
        neutral: Some("#B8A47A"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#FFB37A"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070605",
                percent: 0.0,
            },
            GradientStop {
                color: "#18140F",
                percent: 40.0,
            },
            GradientStop {
                color: "#2C2114",
                percent: 70.0,
            },
            GradientStop {
                color: "#7A4E2B",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#15140F",
                percent: 0.0,
            },
            GradientStop {
                color: "#201E18",
                percent: 40.0,
            },
            GradientStop {
                color: "#3A2A1E",
                percent: 80.0,
            },
            GradientStop {
                color: "#742D00",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#DDCDBA",
            accent: "#FF9B5A",
            muted: "#BDA78C",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#FFB37A"),
                neutral: Some("#C4B48F"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#070605",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0D0D0B",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#241B14",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#794F35",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#15140F",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#201E18",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2E2A23",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#6F4E3D",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#E1D3C0"),
                    accent: Some("#FFB37A"),
                    muted: Some("#B8AB88"),
                },
            },
        }),
        desktop: None,
    },
};
