use mutualzz_ui_core::{
    ColorLike, Theme, ThemeColors, ThemeKind, ThemeStyle, ThemeTypography, TypographyColors,
    base_dark_theme, base_light_theme, hex,
};

use super::build_gradient_background::build_gradient_background;
use crate::types::{
    PartialSemanticColors, ThemeDefinition, ThemeGradients, ThemePlatform, ThemeTypographyColors,
};

fn resolve_platform_colors(
    definition: &ThemeDefinition,
    platform: ThemePlatform,
) -> PartialSemanticColors {
    definition.colors.merged(
        definition
            .platforms
            .get(platform)
            .map(|platform_theme| &platform_theme.colors),
    )
}

fn resolve_platform_typography(
    definition: &ThemeDefinition,
    platform: ThemePlatform,
) -> ThemeTypographyColors {
    definition.typography.colors.merged(
        definition
            .platforms
            .get(platform)
            .map(|platform_theme| &platform_theme.typography.colors),
    )
}

fn resolve_platform_gradients(
    definition: &ThemeDefinition,
    platform: ThemePlatform,
) -> Option<ThemeGradients> {
    let gradients = definition.gradients?;
    let platform_gradients = definition
        .platforms
        .get(platform)
        .and_then(|platform_theme| platform_theme.gradients);
    Some(ThemeGradients {
        background: platform_gradients
            .and_then(|overrides| overrides.background)
            .unwrap_or(gradients.background),
        surface: platform_gradients
            .and_then(|overrides| overrides.surface)
            .unwrap_or(gradients.surface),
    })
}

pub fn build_theme(definition: &ThemeDefinition, platform: ThemePlatform) -> Theme {
    let base = match definition.kind {
        ThemeKind::Dark => base_dark_theme(),
        ThemeKind::Light => base_light_theme(),
    };
    let colors = resolve_platform_colors(definition, platform);
    let typography = resolve_platform_typography(definition, platform);
    let gradients = resolve_platform_gradients(definition, platform);

    let primary = colors.primary.map_or(base.colors.primary, hex);
    let gradient_style = (definition.style == ThemeStyle::Gradient)
        .then_some(gradients)
        .flatten();

    let background = match gradient_style {
        Some(gradients) => build_gradient_background(gradients.background, primary, platform),
        None => colors
            .background
            .map_or(base.colors.background, |color| ColorLike::Solid(hex(color))),
    };
    let surface = match gradient_style {
        Some(gradients) => build_gradient_background(gradients.surface, primary, platform),
        None => colors
            .surface
            .map_or(base.colors.surface, |color| ColorLike::Solid(hex(color))),
    };

    Theme {
        id: definition.id.into(),
        name: definition.name.into(),
        description: definition.description.into(),
        adaptive: definition.adaptive,
        kind: definition.kind,
        style: definition.style,
        colors: ThemeColors {
            primary,
            neutral: colors.neutral.map_or(base.colors.neutral, hex),
            background,
            surface,
            danger: colors.danger.map_or(base.colors.danger, hex),
            warning: colors.warning.map_or(base.colors.warning, hex),
            success: colors.success.map_or(base.colors.success, hex),
            info: colors.info.map_or(base.colors.info, hex),
            ..base.colors
        },
        typography: ThemeTypography {
            colors: TypographyColors {
                primary: hex(typography.primary),
                secondary: hex(typography.secondary),
                accent: hex(typography.accent),
                muted: hex(typography.muted),
            },
            ..base.typography
        },
        ..base
    }
}
