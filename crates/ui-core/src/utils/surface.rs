use gpui::Hsla;

use crate::types::{ColorLike, GradientFill, ResolvedColorLike, Theme};
use crate::utils::color_utils::with_alpha;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlaySurfaceRole {
    Tooltip,
    Menu,
    Popover,
    Modal,
    Toolbar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperSurfaceRole {
    Chrome,
    Content,
    Card,
    Popout,
    Composer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceRole {
    Wallpaper(WallpaperSurfaceRole),
    Overlay(OverlaySurfaceRole),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperVariant {
    Plain,
    Outlined,
    Soft,
    Solid,
    Elevation,
}

const fn overlay_opacity(role: OverlaySurfaceRole) -> u8 {
    match role {
        OverlaySurfaceRole::Tooltip => 92,
        OverlaySurfaceRole::Menu => 95,
        OverlaySurfaceRole::Popover => 88,
        OverlaySurfaceRole::Modal => 97,
        OverlaySurfaceRole::Toolbar => 90,
    }
}

const fn variant_opacity(variant: PaperVariant) -> u8 {
    match variant {
        PaperVariant::Solid => 100,
        PaperVariant::Elevation => 95,
        PaperVariant::Outlined => 92,
        PaperVariant::Plain => 88,
        PaperVariant::Soft => 10,
    }
}

pub fn is_gradient_theme(theme: &Theme) -> bool {
    matches!(theme.colors.surface, ColorLike::LinearGradient(_))
        || matches!(theme.colors.background, ColorLike::LinearGradient(_))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThemeWallpaper {
    pub brightness: Option<u8>,
    pub saturation: Option<u8>,
    pub overlay: Option<u8>,
    pub chrome: Option<u8>,
    pub content: Option<u8>,
    pub card: Option<u8>,
    pub popout: Option<u8>,
    pub composer: Option<u8>,
    pub blur: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallpaperSettings {
    pub brightness: u8,
    pub saturation: u8,
    pub overlay: u8,
    pub chrome: u8,
    pub content: u8,
    pub card: u8,
    pub popout: u8,
    pub composer: u8,
    pub blur: u8,
}

pub const DEFAULT_WALLPAPER_DARK: WallpaperSettings = WallpaperSettings {
    brightness: 100,
    saturation: 100,
    overlay: 28,
    chrome: 76,
    content: 54,
    card: 52,
    popout: 88,
    composer: 74,
    blur: 0,
};

pub const DEFAULT_WALLPAPER_LIGHT: WallpaperSettings = WallpaperSettings {
    brightness: 100,
    saturation: 100,
    overlay: 12,
    chrome: 80,
    content: 58,
    card: 56,
    popout: 92,
    composer: 78,
    blur: 0,
};

pub fn wallpaper_settings(theme: &Theme) -> WallpaperSettings {
    let defaults = match theme.kind {
        crate::types::ThemeKind::Light => DEFAULT_WALLPAPER_LIGHT,
        crate::types::ThemeKind::Dark => DEFAULT_WALLPAPER_DARK,
    };
    let Some(stored) = theme.wallpaper else {
        return defaults;
    };
    WallpaperSettings {
        brightness: stored.brightness.unwrap_or(defaults.brightness),
        saturation: stored.saturation.unwrap_or(defaults.saturation),
        overlay: stored.overlay.unwrap_or(defaults.overlay),
        chrome: stored.chrome.unwrap_or(defaults.chrome),
        content: stored.content.unwrap_or(defaults.content),
        card: stored.card.unwrap_or(defaults.card),
        popout: stored.popout.unwrap_or(defaults.popout),
        composer: stored.composer.unwrap_or(defaults.composer),
        blur: stored.blur.unwrap_or(defaults.blur),
    }
}

pub fn wallpaper_surface_alpha(theme: &Theme, role: WallpaperSurfaceRole) -> u8 {
    let settings = wallpaper_settings(theme);
    match role {
        WallpaperSurfaceRole::Chrome => settings.chrome,
        WallpaperSurfaceRole::Content => settings.content,
        WallpaperSurfaceRole::Card => settings.card,
        WallpaperSurfaceRole::Popout => settings.popout,
        WallpaperSurfaceRole::Composer => settings.composer,
    }
}

pub fn wallpaper_surface_fill(theme: &Theme, role: WallpaperSurfaceRole) -> PanelFill {
    let alpha = wallpaper_surface_alpha(theme, role);
    PanelFill::from_color(
        theme
            .colors
            .surface
            .resolve()
            .map_colors(|color| with_alpha(color, alpha)),
    )
}

pub fn wallpaper_role_has_shadow(role: WallpaperSurfaceRole) -> bool {
    matches!(
        role,
        WallpaperSurfaceRole::Popout | WallpaperSurfaceRole::Composer
    )
}

pub fn wallpaper_scrim(theme: &Theme) -> Hsla {
    let settings = wallpaper_settings(theme);
    let base = match theme.colors.background {
        ColorLike::LinearGradient(_) => theme.colors.surface.solid(),
        ColorLike::Solid(color) => color,
    };
    with_alpha(base, (f32::from(settings.overlay) * 0.55).round() as u8)
}

pub fn wallpaper_dim(theme: &Theme) -> Hsla {
    let settings = wallpaper_settings(theme);
    let alpha = ((f32::from(settings.overlay) * 0.4) / 100.0).clamp(0.0, 1.0);
    match theme.kind {
        crate::types::ThemeKind::Light => Hsla {
            h: 0.0,
            s: 0.0,
            l: 1.0,
            a: alpha,
        },
        crate::types::ThemeKind::Dark => Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: alpha,
        },
    }
}

pub fn wallpaper_divider(theme: &Theme) -> Hsla {
    with_alpha(theme.colors.surface.solid(), 22)
}

pub fn resolve_surface_opacity(
    theme: &Theme,
    variant: PaperVariant,
    elevation: i8,
    surface_role: Option<SurfaceRole>,
    has_wallpaper: bool,
) -> u8 {
    if variant == PaperVariant::Solid {
        return 100;
    }
    if variant == PaperVariant::Soft {
        return variant_opacity(PaperVariant::Soft);
    }
    if elevation == 0 && matches!(variant, PaperVariant::Outlined | PaperVariant::Plain) {
        return 0;
    }
    if !is_gradient_theme(theme) && !has_wallpaper {
        return 100;
    }
    if let Some(SurfaceRole::Overlay(role)) = surface_role {
        return overlay_opacity(role);
    }
    variant_opacity(variant)
}

pub fn resolve_opaque_surface_base(theme: &Theme, elevated_color: &ResolvedColorLike) -> Hsla {
    match theme.colors.background.resolve() {
        ResolvedColorLike::Solid(color) => color,
        ResolvedColorLike::Gradient(gradient) => gradient
            .first_color()
            .or_else(|| elevated_color.first_color())
            .unwrap_or(theme.colors.neutral),
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelFill {
    pub background: Option<Hsla>,
    pub gradient: Option<GradientFill>,
    pub window_fixed: bool,
    pub overlay: Option<Hsla>,
}

impl PanelFill {
    pub fn from_color(color: ResolvedColorLike) -> Self {
        match color {
            ResolvedColorLike::Solid(color) => Self {
                background: Some(color),
                ..Self::default()
            },
            ResolvedColorLike::Gradient(gradient) => Self {
                gradient: Some(gradient),
                ..Self::default()
            },
        }
    }
}

pub fn elevation_overlay(elevation: i8) -> Hsla {
    let strength = (0.04 + f32::from(elevation) * 0.025).clamp(0.0, 0.2);
    Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: strength,
    }
}

pub fn resolve_panel_fill(
    theme: &Theme,
    elevated_color: &ResolvedColorLike,
    variant: PaperVariant,
    elevation: i8,
    surface_role: Option<SurfaceRole>,
    has_wallpaper: bool,
) -> Option<PanelFill> {
    if elevation == 0 && matches!(variant, PaperVariant::Outlined | PaperVariant::Plain) {
        return None;
    }
    let opacity = resolve_surface_opacity(theme, variant, elevation, surface_role, has_wallpaper);
    if opacity >= 100 {
        return Some(match elevated_color.clone() {
            ResolvedColorLike::Gradient(gradient) => PanelFill {
                gradient: Some(gradient),
                window_fixed: true,
                overlay: Some(elevation_overlay(elevation)),
                ..PanelFill::default()
            },
            solid => PanelFill::from_color(solid),
        });
    }
    let tinted = elevated_color
        .clone()
        .map_colors(|color| with_alpha(color, opacity));
    Some(match tinted {
        ResolvedColorLike::Solid(color) => PanelFill {
            background: Some(color),
            ..PanelFill::default()
        },
        ResolvedColorLike::Gradient(gradient) => PanelFill {
            background: Some(resolve_opaque_surface_base(theme, elevated_color)),
            gradient: Some(gradient),
            window_fixed: true,
            overlay: Some(elevation_overlay(elevation)),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::{base_dark_theme, base_light_theme};

    #[test]
    fn wallpaper_roles_use_the_electron_alphas() {
        let dark = base_dark_theme();
        assert_eq!(
            wallpaper_surface_alpha(&dark, WallpaperSurfaceRole::Chrome),
            76
        );
        assert_eq!(
            wallpaper_surface_alpha(&dark, WallpaperSurfaceRole::Card),
            52
        );
        let light = base_light_theme();
        assert_eq!(
            wallpaper_surface_alpha(&light, WallpaperSurfaceRole::Composer),
            78
        );
        let fill = wallpaper_surface_fill(&dark, WallpaperSurfaceRole::Content);
        assert!((fill.background.unwrap().a - 0.54).abs() < 1e-6);
        assert!(wallpaper_role_has_shadow(WallpaperSurfaceRole::Popout));
        assert!(!wallpaper_role_has_shadow(WallpaperSurfaceRole::Chrome));
    }

    #[test]
    fn wallpaper_overlays_follow_the_theme_kind() {
        let dark = base_dark_theme();
        let dim = wallpaper_dim(&dark);
        assert_eq!(dim.l, 0.0);
        assert!((dim.a - 0.112).abs() < 1e-6);
        assert!((wallpaper_scrim(&dark).a - 0.15).abs() < 1e-6);
        let light = base_light_theme();
        assert_eq!(wallpaper_dim(&light).l, 1.0);
        assert!((wallpaper_divider(&dark).a - 0.22).abs() < 1e-6);
    }

    #[test]
    fn a_wallpaper_makes_plain_panels_translucent_like_a_gradient_theme() {
        let dark = base_dark_theme();
        assert_eq!(
            resolve_surface_opacity(&dark, PaperVariant::Elevation, 1, None, false),
            100
        );
        assert!(resolve_surface_opacity(&dark, PaperVariant::Elevation, 1, None, true) < 100);
    }

    #[test]
    fn stored_wallpaper_values_override_the_defaults() {
        let mut theme = base_dark_theme();
        assert_eq!(wallpaper_settings(&theme), DEFAULT_WALLPAPER_DARK);
        theme.wallpaper = Some(ThemeWallpaper {
            blur: Some(12),
            chrome: Some(40),
            ..ThemeWallpaper::default()
        });
        let settings = wallpaper_settings(&theme);
        assert_eq!(settings.blur, 12);
        assert_eq!(settings.chrome, 40);
        assert_eq!(settings.overlay, DEFAULT_WALLPAPER_DARK.overlay);
    }
}
