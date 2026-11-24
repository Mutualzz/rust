use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const MIST_OF_HOPE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "mistOfHope",
    name: "Mist of Hope",
    description: "Soft, uplifting tones with airy blue-gray hints.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        background: Some("#F6FAFB"),
        surface: Some("#EEF5F8"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#3F6070",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#3F6070"),
                neutral: Some("#4A5360"),
                background: Some("#F3F5F7"),
                surface: Some("#E9EEF2"),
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
