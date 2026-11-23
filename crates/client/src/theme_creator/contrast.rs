use mutualzz_protocol::ApiTheme;

use crate::theme_adaptation::{contrast_ratio, visible_solid_color_stops};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastTextColor {
    Primary,
    Secondary,
    Accent,
    Muted,
}

impl ContrastTextColor {
    pub const ALL: [Self; 4] = [Self::Primary, Self::Secondary, Self::Accent, Self::Muted];

    pub fn target(self) -> f64 {
        match self {
            Self::Primary | Self::Secondary => 4.5,
            Self::Accent | Self::Muted => 3.0,
        }
    }

    pub fn short_label_key(self) -> &'static str {
        match self {
            Self::Primary => "settings:themeCreator.colors.primaryTextShort",
            Self::Secondary => "settings:themeCreator.colors.secondaryTextShort",
            Self::Accent => "settings:themeCreator.colors.accentTextShort",
            Self::Muted => "settings:themeCreator.colors.mutedTextShort",
        }
    }

    pub fn value(self, theme: &ApiTheme) -> &str {
        let colors = &theme.typography.colors;
        match self {
            Self::Primary => &colors.primary,
            Self::Secondary => &colors.secondary,
            Self::Accent => &colors.accent,
            Self::Muted => &colors.muted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastSurface {
    Background,
    Surface,
}

impl ContrastSurface {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Background => "settings:themeCreator.contrast.background",
            Self::Surface => "settings:themeCreator.contrast.surface",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastResult {
    pub ratio: f64,
    pub surface: ContrastSurface,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastIssue {
    pub text_color: ContrastTextColor,
    pub ratio: f64,
    pub target: f64,
    pub surface: ContrastSurface,
}

pub fn find_lowest_contrast(
    text_color: &str,
    background: &str,
    surface: &str,
) -> Option<ContrastResult> {
    [
        (ContrastSurface::Background, background),
        (ContrastSurface::Surface, surface),
    ]
    .into_iter()
    .flat_map(|(surface_kind, value)| {
        visible_solid_color_stops(value)
            .into_iter()
            .map(move |stop| (surface_kind, stop))
    })
    .filter_map(|(surface_kind, stop)| {
        contrast_ratio(text_color, &stop).map(|ratio| ContrastResult {
            ratio,
            surface: surface_kind,
        })
    })
    .min_by(|first, second| first.ratio.total_cmp(&second.ratio))
}

pub fn find_contrast_issue(
    theme: &ApiTheme,
    text_color: ContrastTextColor,
) -> Option<ContrastIssue> {
    let lowest = find_lowest_contrast(
        text_color.value(theme),
        &theme.colors.background,
        &theme.colors.surface,
    )?;
    let target = text_color.target();
    (lowest.ratio < target).then_some(ContrastIssue {
        text_color,
        ratio: lowest.ratio,
        target,
        surface: lowest.surface,
    })
}

pub fn find_worst_contrast_issue(theme: &ApiTheme) -> Option<ContrastIssue> {
    ContrastTextColor::ALL
        .into_iter()
        .filter_map(|text_color| find_contrast_issue(theme, text_color))
        .min_by(|first, second| {
            (first.ratio / first.target).total_cmp(&(second.ratio / second.target))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_creator::base_theme;

    #[test]
    fn readable_base_theme_has_no_issues() {
        assert_eq!(find_worst_contrast_issue(&base_theme(true)), None);
    }

    #[test]
    fn dark_text_on_a_dark_theme_is_reported_against_the_worst_surface() {
        let mut theme = base_theme(true);
        theme.colors.background = "#101010".to_owned();
        theme.colors.surface = "#202020".to_owned();
        theme.typography.colors.primary = "#333333".to_owned();
        let issue = find_contrast_issue(&theme, ContrastTextColor::Primary).expect("primary fails");
        assert_eq!(issue.surface, ContrastSurface::Surface);
        assert!(issue.ratio < 4.5);
        assert_eq!(issue.target, 4.5);
    }

    #[test]
    fn every_gradient_stop_counts() {
        let mut theme = base_theme(true);
        theme.colors.background = "linear-gradient(90deg, #000000, #f0f0f0)".to_owned();
        theme.colors.surface = "#000000".to_owned();
        theme.typography.colors.primary = "#ffffff".to_owned();
        let issue =
            find_contrast_issue(&theme, ContrastTextColor::Primary).expect("light stop fails");
        assert_eq!(issue.surface, ContrastSurface::Background);
    }

    #[test]
    fn zero_width_gradient_stops_are_ignored() {
        let mut theme = base_theme(true);
        theme.colors.background =
            "linear-gradient(90deg,#000000 0%,#101010 100%,#ffffff 100%)".to_owned();
        theme.colors.surface = "#000000".to_owned();
        theme.typography.colors.primary = "#ffffff".to_owned();
        assert_eq!(
            find_contrast_issue(&theme, ContrastTextColor::Primary),
            None
        );
    }

    #[test]
    fn worst_issue_is_ranked_by_distance_from_its_target() {
        let mut theme = base_theme(true);
        theme.colors.background = "#000000".to_owned();
        theme.colors.surface = "#000000".to_owned();
        theme.typography.colors.primary = "#555555".to_owned();
        theme.typography.colors.secondary = "#ffffff".to_owned();
        theme.typography.colors.accent = "#ffffff".to_owned();
        theme.typography.colors.muted = "#4a4a4a".to_owned();
        let worst = find_worst_contrast_issue(&theme).expect("issue");
        assert_eq!(worst.text_color, ContrastTextColor::Primary);
    }
}
