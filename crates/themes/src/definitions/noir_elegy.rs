use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const NOIR_ELEGY_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "noirElegy",
    name: "Noir Elegy",
    description: "Melancholic gothic gradients with dusky purple swaths.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Gothic,
    colors: PartialSemanticColors {
        primary: Some("#A06DDF"),
        neutral: Some("#B3A3D6"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#B884F0"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070609",
                percent: 0.0,
            },
            GradientStop {
                color: "#18101C",
                percent: 40.0,
            },
            GradientStop {
                color: "#241C3A",
                percent: 70.0,
            },
            GradientStop {
                color: "#6B3F7A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#16141B",
                percent: 0.0,
            },
            GradientStop {
                color: "#23232A",
                percent: 40.0,
            },
            GradientStop {
                color: "#2E2738",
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
            accent: "#B68EE6",
            muted: "#A69BBC",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#B884F0"),
                neutral: Some("#C2B5D8"),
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
                        color: "#0D0D10",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#1B1426",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#6B3F7A",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#16141B",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23232A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2E2738",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#4A3A5A",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#E1D2F2"),
                    accent: Some("#BC8BF1"),
                    muted: Some("#B7A8CC"),
                },
            },
        }),
        desktop: None,
    },
};
