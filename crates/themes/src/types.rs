pub use mutualzz_ui_core::GradientStop;
use mutualzz_ui_core::{ThemeKind, ThemeStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePlatform {
    Mobile,
    Desktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialSemanticColors {
    pub primary: Option<&'static str>,
    pub neutral: Option<&'static str>,
    pub background: Option<&'static str>,
    pub surface: Option<&'static str>,
    pub danger: Option<&'static str>,
    pub warning: Option<&'static str>,
    pub success: Option<&'static str>,
    pub info: Option<&'static str>,
}

impl PartialSemanticColors {
    pub const EMPTY: Self = Self {
        primary: None,
        neutral: None,
        background: None,
        surface: None,
        danger: None,
        warning: None,
        success: None,
        info: None,
    };

    pub fn merged(self, overrides: Option<&Self>) -> Self {
        let Some(overrides) = overrides else {
            return self;
        };
        Self {
            primary: overrides.primary.or(self.primary),
            neutral: overrides.neutral.or(self.neutral),
            background: overrides.background.or(self.background),
            surface: overrides.surface.or(self.surface),
            danger: overrides.danger.or(self.danger),
            warning: overrides.warning.or(self.warning),
            success: overrides.success.or(self.success),
            info: overrides.info.or(self.info),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTypographyColors {
    pub primary: &'static str,
    pub secondary: &'static str,
    pub accent: &'static str,
    pub muted: &'static str,
}

impl ThemeTypographyColors {
    pub fn merged(self, overrides: Option<&PartialTypographyColors>) -> Self {
        let Some(overrides) = overrides else {
            return self;
        };
        Self {
            primary: overrides.primary.unwrap_or(self.primary),
            secondary: overrides.secondary.unwrap_or(self.secondary),
            accent: overrides.accent.unwrap_or(self.accent),
            muted: overrides.muted.unwrap_or(self.muted),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialTypographyColors {
    pub primary: Option<&'static str>,
    pub secondary: Option<&'static str>,
    pub accent: Option<&'static str>,
    pub muted: Option<&'static str>,
}

impl PartialTypographyColors {
    pub const EMPTY: Self = Self {
        primary: None,
        secondary: None,
        accent: None,
        muted: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeGradients {
    pub background: &'static [GradientStop],
    pub surface: &'static [GradientStop],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartialThemeGradients {
    pub background: Option<&'static [GradientStop]>,
    pub surface: Option<&'static [GradientStop]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeDefinitionTypography {
    pub colors: ThemeTypographyColors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformTypography {
    pub colors: PartialTypographyColors,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformTheme {
    pub colors: PartialSemanticColors,
    pub gradients: Option<PartialThemeGradients>,
    pub typography: PlatformTypography,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePlatforms {
    pub mobile: Option<PlatformTheme>,
    pub desktop: Option<PlatformTheme>,
}

impl ThemePlatforms {
    pub fn get(&self, platform: ThemePlatform) -> Option<&PlatformTheme> {
        match platform {
            ThemePlatform::Mobile => self.mobile.as_ref(),
            ThemePlatform::Desktop => self.desktop.as_ref(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub adaptive: bool,
    pub kind: ThemeKind,
    pub style: ThemeStyle,
    pub collection: ThemeCollection,
    pub colors: PartialSemanticColors,
    pub gradients: Option<ThemeGradients>,
    pub typography: ThemeDefinitionTypography,
    pub platforms: ThemePlatforms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeCollection {
    Classic,
    Gothic,
    Romance,
    Ethereal,
    Arcane,
    Ocean,
    Nature,
    Industrial,
}

impl ThemeCollection {
    pub const ORDER: [Self; 8] = [
        Self::Classic,
        Self::Gothic,
        Self::Romance,
        Self::Ethereal,
        Self::Arcane,
        Self::Ocean,
        Self::Nature,
        Self::Industrial,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Classic => "settings:themeCreator.library.collections.classic",
            Self::Gothic => "settings:themeCreator.library.collections.gothic",
            Self::Romance => "settings:themeCreator.library.collections.romance",
            Self::Ethereal => "settings:themeCreator.library.collections.ethereal",
            Self::Arcane => "settings:themeCreator.library.collections.arcane",
            Self::Ocean => "settings:themeCreator.library.collections.ocean",
            Self::Nature => "settings:themeCreator.library.collections.nature",
            Self::Industrial => "settings:themeCreator.library.collections.industrial",
        }
    }
}
