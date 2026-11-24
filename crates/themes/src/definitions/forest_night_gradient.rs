use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const FOREST_NIGHT_GRADIENT_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "forestNightGradient",
    name: "Forest Night",
    description: "Moonlit canopy gradients drifting through deep moss and pine shadow.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Nature,
    colors: PartialSemanticColors {
        primary: Some("#6BCB8A"),
        neutral: Some("#8FAE9A"),
        danger: Some("#FF6B6B"),
        warning: Some("#E8C06A"),
        success: Some("#6BCB8A"),
        info: Some("#5AB8A0"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070C09",
                percent: 0.0,
            },
            GradientStop {
                color: "#0C1410",
                percent: 35.0,
            },
            GradientStop {
                color: "#16241C",
                percent: 70.0,
            },
            GradientStop {
                color: "#1E3A2A",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#122018",
                percent: 0.0,
            },
            GradientStop {
                color: "#1A2E22",
                percent: 40.0,
            },
            GradientStop {
                color: "#244A34",
                percent: 75.0,
            },
            GradientStop {
                color: "#1C4E2C",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#EAF5EE",
            secondary: "#B8D4C4",
            accent: "#6BCB8A",
            muted: "#7A9A88",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors::EMPTY,
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#070C09",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0C1410",
                        percent: 40.0,
                    },
                    GradientStop {
                        color: "#16241C",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#1E3A2A",
                        percent: 100.0,
                    },
                ]),
                surface: None,
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
        desktop: None,
    },
};
