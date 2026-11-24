use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const WITCHING_HOUR_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "witchingHour",
    name: "Witching Hour",
    description: "Mystical, arcane palette with enigmatic violet highlights.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Arcane,
    colors: PartialSemanticColors {
        background: Some("#18101C"),
        surface: Some("#241C3A"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#CFC3E6",
            accent: "#A06DDF",
            muted: "#8B7CA8",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#9F6CDA"),
                neutral: Some("#C2B5E8"),
                background: Some("#0F0D14"),
                surface: Some("#201A2B"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#DACFEE"),
                    accent: Some("#9F6CDA"),
                    muted: Some("#B7A8D2"),
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#A06DDF"),
                neutral: Some("#B3A3D6"),
                danger: Some("#FF5A6B"),
                warning: Some("#F2C572"),
                success: Some("#4DBE9A"),
                info: Some("#B884F0"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
