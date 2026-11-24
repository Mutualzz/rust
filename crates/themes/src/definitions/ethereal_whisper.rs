use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const ETHEREAL_WHISPER_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "etherealWhisper",
    name: "Ethereal Whisper",
    description: "Ethereal gradients with delicate aqua and misty whites.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F0FBFA",
                percent: 0.0,
            },
            GradientStop {
                color: "#E6F7F5",
                percent: 45.0,
            },
            GradientStop {
                color: "#BEEBE7",
                percent: 75.0,
            },
            GradientStop {
                color: "#5AC2BD",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#E9F9F8",
                percent: 0.0,
            },
            GradientStop {
                color: "#D3F3F1",
                percent: 45.0,
            },
            GradientStop {
                color: "#A3E6E2",
                percent: 75.0,
            },
            GradientStop {
                color: "#5AC2BD",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#1A6764",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#2AA8A3"),
                neutral: Some("#4A5E5E"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#F0FBFA",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#DFF7F5",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#AEEBE7",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#56C2BD",
                        percent: 100.0,
                    },
                ]),
                surface: Some(&[
                    GradientStop {
                        color: "#E9F9F8",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#CDF3F1",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#9BE6E2",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#58C1BD",
                        percent: 100.0,
                    },
                ]),
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#3CB8B3"),
                neutral: Some("#7CA7A7"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#3FB8AD"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
