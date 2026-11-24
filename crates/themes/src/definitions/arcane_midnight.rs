use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const ARCANE_MIDNIGHT_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "arcaneMidnight",
    name: "Arcane Midnight",
    description: "Mystical arcane gradients with rich violet-blue layers.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Arcane,
    colors: PartialSemanticColors {
        primary: Some("#A06DDF"),
        neutral: Some("#B3A3D6"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#6C8CFF"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070608",
                percent: 0.0,
            },
            GradientStop {
                color: "#14101C",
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
                color: "#19162A",
                percent: 0.0,
            },
            GradientStop {
                color: "#23203A",
                percent: 40.0,
            },
            GradientStop {
                color: "#3A2C5A",
                percent: 80.0,
            },
            GradientStop {
                color: "#4B1D84",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#CFC3E6",
            accent: "#A06DDF",
            muted: "#8B7CA8",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#B884F0"),
                neutral: Some("#C2B5E8"),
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
                        color: "#18142A",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#4D3A66",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#19162A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23203A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#312A52",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#56407A",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#DACFEE"),
                    accent: Some("#B884F0"),
                    muted: Some("#B7A8D2"),
                },
            },
        }),
        desktop: None,
    },
};
