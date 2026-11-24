use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const GRUNGE_INDUSTRIAL_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "grungeIndustrial",
    name: "Grunge & Industrial",
    description: "Grunge industrial palette inspired by 90s underground scenes.",
    adaptive: false,
    kind: ThemeKind::Dark,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Industrial,
    colors: PartialSemanticColors {
        background: Some("#18140F"),
        surface: Some("#2C2114"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#F3F6FA",
            secondary: "#D8C6B0",
            accent: "#FF9B5A",
            muted: "#A88B67",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#D09663"),
                neutral: Some("#C4B48F"),
                background: Some("#100F0D"),
                surface: Some("#27241A"),
                danger: Some("#FF6B6B"),
                warning: Some("#F3CE72"),
                success: Some("#5CC8A6"),
                info: Some("#64A9FF"),
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    primary: Some("#F5F5F7"),
                    secondary: Some("#E1D3C0"),
                    accent: Some("#D09663"),
                    muted: Some("#B8AB88"),
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#FF9B5A"),
                neutral: Some("#B8A47A"),
                danger: Some("#FF5A6B"),
                warning: Some("#F2C572"),
                success: Some("#4DBE9A"),
                info: Some("#FFB37A"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
