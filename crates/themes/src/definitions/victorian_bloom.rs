use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const VICTORIAN_BLOOM_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "victorianBloom",
    name: "Victorian Bloom",
    description: "Light theme with Victorian floral tones and muted warmth.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Romance,
    colors: PartialSemanticColors {
        background: Some("#FBFCF9"),
        surface: Some("#F4F7F2"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#B58526",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#8A6C36"),
                neutral: Some("#5A5842"),
                background: Some("#F5F6F1"),
                surface: Some("#EBF1EA"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#8A6C36"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#D6A23A"),
                neutral: Some("#A89A62"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#F0D27A"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
