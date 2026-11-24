use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{
    PartialSemanticColors, PartialTypographyColors, PlatformTheme, PlatformTypography,
    ThemeCollection, ThemeDefinition, ThemeDefinitionTypography, ThemePlatforms,
    ThemeTypographyColors,
};

pub const VELVET_LULLABY_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: "velvetLullaby",
    name: "Velvet Lullaby",
    description: "Vintage, dramatic palette with soft rose tones.",
    adaptive: false,
    kind: ThemeKind::Light,
    style: ThemeStyle::Normal,
    collection: ThemeCollection::Romance,
    colors: PartialSemanticColors {
        background: Some("#F9F6F7"),
        surface: Some("#F3EDF0"),
        danger: Some("#B3261E"),
        ..PartialSemanticColors::EMPTY
    },
    gradients: None,
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
            primary: "#1A1A1A",
            secondary: "#3A3A3A",
            accent: "#EE4B75",
            muted: "#5A5A5F",
        },
    },
    platforms: ThemePlatforms {
        mobile: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#914F60"),
                neutral: Some("#5A4652"),
                background: Some("#F4F2F5"),
                surface: Some("#E9E2EA"),
                warning: Some("#8F6500"),
                success: Some("#1F6E34"),
                info: Some("#0F5DA8"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors {
                    accent: Some("#914F60"),
                    ..PartialTypographyColors::EMPTY
                },
            },
        }),
        desktop: Some(PlatformTheme {
            colors: PartialSemanticColors {
                primary: Some("#F48CA7"),
                neutral: Some("#CDAFB9"),
                warning: Some("#B15A14"),
                success: Some("#2F7A54"),
                info: Some("#F48CA7"),
                ..PartialSemanticColors::EMPTY
            },
            gradients: None,
            typography: PlatformTypography {
                colors: PartialTypographyColors::EMPTY,
            },
        }),
    },
};
