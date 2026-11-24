use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const ARCANE_SUNRISE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "arcaneSunrise",
    name: "Arcane Sunrise",
    description: "Warm mystical morning glow with soft green highlights.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Arcane,
    colors: PartialSemanticColors {
        background: Some("#F5F9F6"),
        surface: Some("#E9F4EA"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#3A7C6A",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#3A7C6A"),
                neutral: Some("#5A4A3A"),
                background: Some("#F6F3F0"),
                surface: Some("#ECE6E2"),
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
                primary: Some("#4DBE9A"),
                neutral: Some("#7CA88A"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#A7E1C9"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
