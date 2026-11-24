use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialThemeGradients, PartialTypographyColors,
    PlatformTheme, PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const MOURNING_MIST_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "mourningMist",
    name: "Mourning Mist",
    description: "Misty muted gradients with solemn, soft tones.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Gothic,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#FBFBFC",
                percent: 0.0,
            },
            GradientStop {
                color: "#F5F5F7",
                percent: 45.0,
            },
            GradientStop {
                color: "#ECE9EE",
                percent: 75.0,
            },
            GradientStop {
                color: "#B37E80",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#F4F2F4",
                percent: 0.0,
            },
            GradientStop {
                color: "#ECE7EA",
                percent: 45.0,
            },
            GradientStop {
                color: "#D9C8CA",
                percent: 75.0,
            },
            GradientStop {
                color: "#B37E80",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#212121",
            accent: "#573535",
            muted: "#3E3E41",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#7A4A4A"),
                neutral: Some("#554848"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: Some(PartialThemeGradients {
                background: Some(&[
                    GradientStop {
                        color: "#FBFBFC",
                        percent: 0.0,
                    },
                    GradientStop {
                        color: "#F5F5F7",
                        percent: 45.0,
                    },
                    GradientStop {
                        color: "#ECE9EE",
                        percent: 75.0,
                    },
                    GradientStop {
                        color: "#A88082",
                        percent: 100.0,
                    },
                ]),
                surface: None,
            }),
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#A88082"),
                neutral: Some("#A89A9A"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#B37E80"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
