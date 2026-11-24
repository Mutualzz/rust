use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const VIOLET_NOCTURNE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "violetNocturne",
    name: "Violet Nocturne",
    description: "Gothic violet gradient backgrounds with soft transitions.",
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
                color: "#F2F4FB",
                percent: 0.0,
            },
            GradientStop {
                color: "#E9ECFB",
                percent: 45.0,
            },
            GradientStop {
                color: "#D0D5F8",
                percent: 75.0,
            },
            GradientStop {
                color: "#827BEF",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#E9EAF7",
                percent: 0.0,
            },
            GradientStop {
                color: "#D6D9F6",
                percent: 45.0,
            },
            GradientStop {
                color: "#B7BFF3",
                percent: 75.0,
            },
            GradientStop {
                color: "#7E78F0",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#1F1F1F",
            accent: "#192BA0",
            muted: "#3B3B3E",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#5C6FE6"),
                neutral: Some("#4A4F63"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#A06DDF"),
                neutral: Some("#B3A3D6"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#A06DDF"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
