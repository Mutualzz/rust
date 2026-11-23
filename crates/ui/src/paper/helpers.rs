use gpui::{BoxShadow, Hsla, point, px};
use mutualzz_ui_core::{
    GradientFill, PanelFill, PaperVariant, ResolvedColorLike, SurfaceRole, Theme,
    dynamic_elevation_color_like, is_light, negate, resolve_color, resolve_panel_fill,
    resolve_typography_color, wallpaper_role_has_shadow, wallpaper_surface_fill, with_alpha,
};

use super::types::PaperProps;

#[derive(Debug, Clone, PartialEq)]
pub struct PaperStyles {
    pub background: Option<Hsla>,
    pub gradient: Option<GradientFill>,
    pub border_color: Option<Hsla>,
    pub text_color: Option<Hsla>,
    pub shadow: Option<BoxShadow>,
    pub window_fixed: bool,
    pub overlay: Option<Hsla>,
    pub inset_shadows: Vec<BoxShadow>,
}

impl PaperStyles {
    pub fn color_at(&self, position: f32) -> Option<Hsla> {
        let sampled = self
            .gradient
            .as_ref()
            .and_then(|gradient| gradient.sample(position));
        match (self.background, sampled) {
            (Some(background), Some(sampled)) => Some(background.blend(sampled)),
            (background, sampled) => background.or(sampled),
        }
    }
}

fn elevation_shadow(elevation: u8) -> BoxShadow {
    let level = f32::from(elevation);
    BoxShadow {
        color: Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.1 + level * 0.05,
        },
        offset: point(px(0.0), px(2.0 + level)),
        blur_radius: px(8.0 + level * 2.0),
        spread_radius: px(0.0),
        inset: false,
    }
}

pub fn resolve_paper_styles(theme: &Theme, props: &PaperProps) -> PaperStyles {
    let resolved_color = resolve_color(props.color, theme);
    let resolved_text_color = resolve_typography_color(props.text_color, theme);
    let elevation = props.elevation;

    let base_color = if props.variant == PaperVariant::Solid {
        ResolvedColorLike::Solid(resolved_color)
    } else {
        theme.colors.surface.resolve()
    };
    let elevated_color =
        dynamic_elevation_color_like(base_color, i8::try_from(elevation).unwrap_or(i8::MAX));
    let has_wallpaper = crate::theme_provider::has_wallpaper();
    let panel_fill = resolve_panel_fill(
        theme,
        &elevated_color,
        props.variant,
        elevation,
        props.surface_role,
        has_wallpaper,
    )
    .unwrap_or_default();

    let wallpaper_role = match props.surface_role {
        Some(SurfaceRole::Wallpaper(role)) if has_wallpaper => Some(role),
        _ => None,
    };
    let styles = variant_styles(
        theme,
        props,
        &elevated_color,
        panel_fill,
        resolved_color,
        resolved_text_color,
        elevation,
    );
    match wallpaper_role {
        Some(role) => {
            let fill = wallpaper_surface_fill(theme, role);
            PaperStyles {
                background: fill.background,
                gradient: fill.gradient,
                shadow: wallpaper_role_has_shadow(role).then(wallpaper_shadow),
                window_fixed: false,
                overlay: None,
                inset_shadows: Vec::new(),
                ..styles
            }
        }
        None => styles,
    }
}

fn raised_edge_shadows() -> Vec<BoxShadow> {
    let white = |alpha: f32| Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: alpha,
    };
    vec![
        BoxShadow {
            color: white(0.16),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        },
        BoxShadow {
            color: white(0.06),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(1.0),
            inset: true,
        },
    ]
}

fn wallpaper_shadow() -> BoxShadow {
    BoxShadow {
        color: Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.22,
        },
        offset: point(px(0.0), px(4.0)),
        blur_radius: px(18.0),
        spread_radius: px(0.0),
        inset: false,
    }
}

fn variant_styles(
    theme: &Theme,
    props: &PaperProps,
    elevated_color: &ResolvedColorLike,
    panel_fill: PanelFill,
    resolved_color: Hsla,
    resolved_text_color: Option<Hsla>,
    elevation: u8,
) -> PaperStyles {
    let elevated_color = elevated_color.clone();
    match props.variant {
        PaperVariant::Elevation => PaperStyles {
            inset_shadows: if panel_fill.gradient.is_some() {
                raised_edge_shadows()
            } else {
                Vec::new()
            },
            background: panel_fill.background,
            gradient: panel_fill.gradient,
            window_fixed: panel_fill.window_fixed,
            overlay: panel_fill.overlay,
            border_color: None,
            text_color: None,
            shadow: Some(elevation_shadow(elevation)),
        },
        PaperVariant::Solid => {
            let primary_text = theme.typography.colors.primary;
            PaperStyles {
                background: elevated_color.first_color(),
                gradient: None,
                border_color: None,
                text_color: Some(if is_light(resolved_color) {
                    negate(primary_text)
                } else {
                    primary_text
                }),
                shadow: None,
                window_fixed: false,
                overlay: None,
                inset_shadows: Vec::new(),
            }
        }
        PaperVariant::Outlined => PaperStyles {
            background: panel_fill.background,
            gradient: panel_fill.gradient,
            window_fixed: panel_fill.window_fixed,
            overlay: panel_fill.overlay,
            inset_shadows: Vec::new(),
            border_color: Some(with_alpha(resolved_color, 20)),
            text_color: resolved_text_color,
            shadow: None,
        },
        PaperVariant::Plain => PaperStyles {
            background: panel_fill.background,
            gradient: panel_fill.gradient,
            window_fixed: panel_fill.window_fixed,
            overlay: panel_fill.overlay,
            inset_shadows: Vec::new(),
            border_color: None,
            text_color: resolved_text_color,
            shadow: None,
        },
        PaperVariant::Soft => {
            let soft_fill = PanelFill::from_color(
                if elevation == 0 {
                    ResolvedColorLike::Solid(resolved_color)
                } else {
                    elevated_color
                }
                .map_colors(|color| with_alpha(color, 10)),
            );
            PaperStyles {
                background: soft_fill.background,
                gradient: soft_fill.gradient,
                border_color: None,
                text_color: resolved_text_color,
                shadow: None,
                window_fixed: false,
                overlay: None,
                inset_shadows: Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::{ColorValue, base_dark_theme, dynamic_elevation};

    use super::*;

    #[test]
    fn outlined_at_rest_is_transparent_with_a_twenty_percent_border() {
        let theme = base_dark_theme();
        let styles = resolve_paper_styles(
            &theme,
            &PaperProps {
                variant: PaperVariant::Outlined,
                ..PaperProps::default()
            },
        );
        assert_eq!(styles.background, None);
        let border = styles.border_color.unwrap();
        assert!((border.a - 0.2).abs() < f32::EPSILON);
        assert_eq!(Hsla { a: 1.0, ..border }, theme.colors.neutral);
    }

    #[test]
    fn elevation_lightens_the_surface_and_adds_the_formula_shadow() {
        let theme = base_dark_theme();
        let styles = resolve_paper_styles(
            &theme,
            &PaperProps {
                elevation: 5,
                ..PaperProps::default()
            },
        );
        assert_eq!(
            styles.background,
            Some(dynamic_elevation(theme.colors.surface.solid(), 5))
        );
        let shadow = styles.shadow.unwrap();
        assert_eq!(shadow.blur_radius, px(18.0));
        assert!((shadow.color.a - 0.35).abs() < 1e-6);
    }

    #[test]
    fn gradient_theme_tints_each_stop_over_the_opaque_background_base() {
        const STOPS: &[mutualzz_ui_core::GradientStop] = &[
            mutualzz_ui_core::GradientStop {
                color: "#101010",
                percent: 0.0,
            },
            mutualzz_ui_core::GradientStop {
                color: "#202020",
                percent: 50.0,
            },
            mutualzz_ui_core::GradientStop {
                color: "#303030",
                percent: 100.0,
            },
        ];
        let gradient =
            mutualzz_ui_core::ColorLike::LinearGradient(mutualzz_ui_core::LinearGradient {
                angle_degrees: 90.0,
                stops: STOPS,
                final_stop: mutualzz_ui_core::hex("#303030"),
            });
        let mut theme = base_dark_theme();
        theme.colors.background = gradient;
        theme.colors.surface = gradient;
        let styles = resolve_paper_styles(
            &theme,
            &PaperProps {
                variant: PaperVariant::Outlined,
                elevation: 1,
                ..PaperProps::default()
            },
        );
        assert_eq!(styles.background, Some(mutualzz_ui_core::hex("#101010")));
        let fill = styles.gradient.unwrap();
        assert_eq!(fill.stops.len(), 3);
        assert!(
            fill.stops
                .iter()
                .all(|stop| (stop.color.a - 0.92).abs() < 1e-6)
        );
        assert_eq!(
            Hsla {
                a: 1.0,
                ..fill.stops[1].color
            },
            Hsla {
                l: mutualzz_ui_core::hex("#202020").l + 0.01,
                ..mutualzz_ui_core::hex("#202020")
            }
        );
    }

    #[test]
    fn solid_on_a_light_color_negates_the_primary_text() {
        let theme = base_dark_theme();
        let light = mutualzz_ui_core::hex("#FFFFFF");
        let styles = resolve_paper_styles(
            &theme,
            &PaperProps {
                variant: PaperVariant::Solid,
                color: ColorValue::Custom(light),
                ..PaperProps::default()
            },
        );
        assert_eq!(
            styles.text_color,
            Some(negate(theme.typography.colors.primary))
        );
    }
}
