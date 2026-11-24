use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    GradientStop, PartialSemanticColors, PartialTypographyColors, PlatformTheme,
    PlatformTypography, ThemeCollection, ThemeDefinition, ThemeDefinitionTypography,
    ThemeGradients, ThemePlatforms, ThemeTypographyColors,
};

pub const SERENE_HORIZON_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "sereneHorizon",
    name: "Serene Horizon",
    description: "Uplifting gradients blending soft sky blues and grays.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Gradient,
    collection: ThemeCollection::Ocean,
    colors: PartialSemanticColors {
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: Some(ThemeGradients {
        background: &[
            GradientStop {
                color: "#F6FAFB",
                percent: 0.0,
            },
            GradientStop {
                color: "#EEF5F8",
                percent: 45.0,
            },
            GradientStop {
                color: "#DDEFF4",
                percent: 75.0,
            },
            GradientStop {
                color: "#8CC0DA",
                percent: 100.0,
            },
        ],
        surface: &[
            GradientStop {
                color: "#EEF6F9",
                percent: 0.0,
            },
            GradientStop {
                color: "#DDEFF4",
                percent: 45.0,
            },
            GradientStop {
                color: "#B7DFEE",
                percent: 75.0,
            },
            GradientStop {
                color: "#8CC0DA",
                percent: 100.0,
            },
        ],
    }),
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#366880",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#4A90B0"),
                neutral: Some("#4A5360"),
                danger: Some("#B3261E"),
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
                primary: Some("#5A8FE6"),
                neutral: Some("#7CA7B7"),
                danger: Some("#B3261E"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#5A8FE6"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
