use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const SILVER_DAWN_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "silverDawn",
    name: "Silver Dawn",
    description: "Cool metallic gradients evoking early morning steel.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F4F7F8",
                percent: 0.0,
            },
            GradientStop {
                color: "#EAF0F2",
                percent: 45.0,
            },
            GradientStop {
                color: "#D8E6E6",
                percent: 75.0,
            },
            GradientStop {
                color: "#86B39E",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#EEF3F3",
                percent: 0.0,
            },
            GradientStop {
                color: "#DCE9E7",
                percent: 45.0,
            },
            GradientStop {
                color: "#B6D6CB",
                percent: 75.0,
            },
            GradientStop {
                color: "#86B39E",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#49567C",
            muted: "#56565B",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#5B8E6F"),
                neutral: Some("#555555"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#3C5E49"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#AEB6CF"),
                neutral: Some("#8C9BAA"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#AEB6CF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
