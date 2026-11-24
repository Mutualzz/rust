use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const GRAVEYARD_WHISPERS_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "graveyardWhispers",
    name: "Graveyard Whispers",
    description: "Muted eerie palette with cold, spectral tones.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Gothic,
    colors: PartialSemanticColors {
        background: Some("#181A1F"),
        surface: Some("#23262E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#C3C9D1",
            accent: "#AEB6CF",
            muted: "#7C8B9C",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#9A9AAF"),
                neutral: Some("#A5B4C2"),
                background: Some("#0E0E11"),
                surface: Some("#222634"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#D0D6DE"),
                    accent: Some("#9A9AAF"),
                    muted: Some("#97A9B8"),
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#AEB6CF"),
                neutral: Some("#8C9BAA"),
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
