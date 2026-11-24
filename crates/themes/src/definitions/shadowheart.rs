use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const SHADOWHEART_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "shadowheart",
    name: "Shadowheart",
    description: "Dystopian industrial palette with cool steel accents.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        background: Some("#181B1F"),
        surface: Some("#232A36"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#B6C3D1",
            accent: "#7C8B9C",
            muted: "#A0A0AA",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#7F82B0"),
                neutral: Some("#B0B0B8"),
                background: Some("#101118"),
                surface: Some("#272C3A"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#D0D0D4"),
                    accent: Some("#7F82B0"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#7C8B9C"),
                neutral: Some("#A0A0AA"),
                danger: Some("#FF5A6B"),
                warning: Some("#F2C572"),
                success: Some("#4DBE9A"),
                info: Some("#7CA7E6"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
