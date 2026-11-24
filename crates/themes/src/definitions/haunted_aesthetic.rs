use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const HAUNTED_AESTHETIC_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "hauntedAesthetic",
    name: "Haunted Aesthetic",
    description: "Ethereal eerie hues with soft blue illumination.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Ethereal,
    colors: PartialSemanticColors {
        background: Some("#14181E"),
        surface: Some("#1B2636"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B6C3D1",
            accent: "#5A8FE6",
            muted: "#7C8B9C",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#87A8E8"),
                neutral: Some("#A5B4C2"),
                background: Some("#0E1012"),
                surface: Some("#1E242C"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#CBD5E8"),
                    accent: Some("#87A8E8"),
                    muted: Some("#97A9B8"),
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#5A8FE6"),
                neutral: Some("#8CA3B7"),
                danger: Some("#FF5A6B"),
                warning: Some("#F2C572"),
                success: Some("#4DBE9A"),
                info: Some("#5CB8E6"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
