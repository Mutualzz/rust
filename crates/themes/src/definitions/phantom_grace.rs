use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const PHANTOM_GRACE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "phantomGrace",
    name: "Phantom Grace",
    description: "Ethereal, slightly eerie soft teal accents.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        background: Some("#F0FBFA"),
        surface: Some("#E6F7F5"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#4A7D79",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#4A7D79"),
                neutral: Some("#4A5E5E"),
                background: Some("#F3F6F5"),
                surface: Some("#E8F0EE"),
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
