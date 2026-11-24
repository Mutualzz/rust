use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const OCEAN_REVERIE_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "oceanReverie",
    name: "Ocean Reverie",
    description: "Deep ocean-inspired calm with muted sea greens.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Ocean,
    colors: PartialSemanticColors {
        background: Some("#F5FAF9"),
        surface: Some("#EAF4F2"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#3A5A4A",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#3A5A4A"),
                neutral: Some("#4A5555"),
                background: Some("#F2F4F3"),
                surface: Some("#E7ECEA"),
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
                primary: Some("#3CA9C8"),
                neutral: Some("#8CA3B7"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#3CA9C8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
