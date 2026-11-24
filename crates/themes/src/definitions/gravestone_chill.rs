use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const GRAVESTONE_CHILL_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "gravestoneChill",
    name: "Gravestone Chill",
    description: "Muted graveyard gradients with chilly stone tones.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Gothic,
    colors: PartialSemanticColors {
        primary: Some("#AEB6CF"),
        neutral: Some("#8C9BAA"),
        danger: Some("#FF5A6B"),
        warning: Some("#F2C572"),
        success: Some("#4DBE9A"),
        info: Some("#7CA7E6"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#070708",
                percent: 0.0,
            },
            GradientStop {
                color: "#181A1F",
                percent: 40.0,
            },
            GradientStop {
                color: "#23262E",
                percent: 70.0,
            },
            GradientStop {
                color: "#49505E",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#15161A",
                percent: 0.0,
            },
            GradientStop {
                color: "#23243A",
                percent: 40.0,
            },
            GradientStop {
                color: "#384052",
                percent: 80.0,
            },
            GradientStop {
                color: "#353D59",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#C3C9D1",
            accent: "#AEB6CF",
            muted: "#95A1AF",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#B7B7D8"),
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
                        color: "#070708",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#0C0D11",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#15161C",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#3C3E4A",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#15161A",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#23243A",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#2F3348",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#485266",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#D0D6DE"),
                    accent: Some("#B7B7D8"),
                    muted: Some("#97A9B8"),
                },
            },
        }),
        desktop: None,
    },
};
