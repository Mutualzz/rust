use gpui::{BoxShadow, Fill, Hsla, Rgba, SharedString};

use crate::themes::TYPOGRAPHY_LEVELS;
use crate::utils::color_utils::{hex, parse_box_shadows, parse_color};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub color: &'static str,
    pub percent: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeStyle {
    Normal,
    Gradient,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearGradient {
    pub angle_degrees: f32,
    pub stops: &'static [GradientStop],
    pub final_stop: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorLike {
    Solid(Hsla),
    LinearGradient(LinearGradient),
}

impl ColorLike {
    pub fn solid(self) -> Hsla {
        match self {
            Self::Solid(color) => color,
            Self::LinearGradient(gradient) => gradient
                .stops
                .first()
                .map_or(gradient.final_stop, |stop| hex(stop.color)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientFillStop {
    pub color: Hsla,
    pub position: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GradientFill {
    pub angle_degrees: f32,
    pub stops: Vec<GradientFillStop>,
}

impl GradientFill {
    pub fn map_colors(mut self, transform: impl Fn(Hsla) -> Hsla) -> Self {
        for stop in &mut self.stops {
            stop.color = transform(stop.color);
        }
        self
    }

    pub fn first_color(&self) -> Option<Hsla> {
        self.stops.first().map(|stop| stop.color)
    }

    pub fn sample(&self, position: f32) -> Option<Hsla> {
        let first = self.stops.first()?;
        let last = self.stops.last()?;
        if position <= first.position {
            return Some(first.color);
        }
        if position >= last.position {
            return Some(last.color);
        }
        let (start, end) = self
            .stops
            .windows(2)
            .map(|pair| (pair[0], pair[1]))
            .find(|(start, end)| position >= start.position && position <= end.position)?;
        let span = end.position - start.position;
        if span <= 0.0 {
            return Some(end.color);
        }
        let progress = (position - start.position) / span;
        let from = start.color.to_rgb();
        let to = end.color.to_rgb();
        let mix = |from_channel: f32, to_channel: f32| {
            from_channel + (to_channel - from_channel) * progress
        };
        Some(Hsla::from(Rgba {
            r: mix(from.r, to.r),
            g: mix(from.g, to.g),
            b: mix(from.b, to.b),
            a: mix(from.a, to.a),
        }))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedColorLike {
    Solid(Hsla),
    Gradient(GradientFill),
}

impl ResolvedColorLike {
    pub fn map_colors(self, transform: impl Fn(Hsla) -> Hsla) -> Self {
        match self {
            Self::Solid(color) => Self::Solid(transform(color)),
            Self::Gradient(gradient) => Self::Gradient(gradient.map_colors(transform)),
        }
    }

    pub fn first_color(&self) -> Option<Hsla> {
        match self {
            Self::Solid(color) => Some(*color),
            Self::Gradient(gradient) => gradient.first_color(),
        }
    }
}

impl LinearGradient {
    pub fn resolve(&self) -> Option<GradientFill> {
        let stops: Vec<GradientFillStop> = self
            .stops
            .iter()
            .filter_map(|stop| {
                parse_color(stop.color).map(|color| GradientFillStop {
                    color,
                    position: stop.percent / 100.0,
                })
            })
            .collect();
        (!stops.is_empty()).then_some(GradientFill {
            angle_degrees: self.angle_degrees,
            stops,
        })
    }
}

impl ColorLike {
    pub fn resolve(self) -> ResolvedColorLike {
        match self {
            Self::Solid(color) => ResolvedColorLike::Solid(color),
            Self::LinearGradient(gradient) => gradient
                .resolve()
                .map_or(ResolvedColorLike::Solid(gradient.final_stop), |fill| {
                    ResolvedColorLike::Gradient(fill)
                }),
        }
    }
}

impl From<ColorLike> for Fill {
    fn from(color: ColorLike) -> Self {
        Fill::from(color.solid())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommonColors {
    pub white: Hsla,
    pub black: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeColors {
    pub common: CommonColors,
    pub primary: Hsla,
    pub neutral: Hsla,
    pub background: ColorLike,
    pub surface: ColorLike,
    pub danger: Hsla,
    pub warning: Hsla,
    pub success: Hsla,
    pub info: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographyColors {
    pub primary: Hsla,
    pub secondary: Hsla,
    pub accent: Hsla,
    pub muted: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeTypography {
    pub levels: TypographyLevels,
    pub font_family: &'static str,
    pub colors: TypographyColors,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub id: SharedString,
    pub name: SharedString,
    pub description: SharedString,
    pub adaptive: bool,
    pub kind: ThemeKind,
    pub style: ThemeStyle,
    pub colors: ThemeColors,
    pub typography: ThemeTypography,
    pub shadows: &'static [&'static str],
    pub wallpaper: Option<crate::utils::ThemeWallpaper>,
}

impl Theme {
    pub fn shadow(&self, elevation: usize) -> Vec<BoxShadow> {
        self.shadows
            .get(elevation)
            .map(|shadow| parse_box_shadows(shadow))
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypographyLevel {
    LabelXs,
    LabelSm,
    BodyXs,
    BodySm,
    BodyMd,
    BodyLg,
    TitleSm,
    TitleMd,
    TitleLg,
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
    DisplayXs,
    DisplaySm,
    DisplayMd,
    DisplayLg,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographyStyle {
    pub font_size: f32,
    pub line_height: f32,
    pub font_weight: f32,
    pub letter_spacing_em: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographyLevels {
    pub label_xs: TypographyStyle,
    pub label_sm: TypographyStyle,
    pub body_xs: TypographyStyle,
    pub body_sm: TypographyStyle,
    pub body_md: TypographyStyle,
    pub body_lg: TypographyStyle,
    pub title_sm: TypographyStyle,
    pub title_md: TypographyStyle,
    pub title_lg: TypographyStyle,
    pub h1: TypographyStyle,
    pub h2: TypographyStyle,
    pub h3: TypographyStyle,
    pub h4: TypographyStyle,
    pub h5: TypographyStyle,
    pub h6: TypographyStyle,
    pub display_xs: TypographyStyle,
    pub display_sm: TypographyStyle,
    pub display_md: TypographyStyle,
    pub display_lg: TypographyStyle,
}

impl TypographyLevels {
    pub const fn get(&self, level: TypographyLevel) -> TypographyStyle {
        match level {
            TypographyLevel::LabelXs => self.label_xs,
            TypographyLevel::LabelSm => self.label_sm,
            TypographyLevel::BodyXs => self.body_xs,
            TypographyLevel::BodySm => self.body_sm,
            TypographyLevel::BodyMd => self.body_md,
            TypographyLevel::BodyLg => self.body_lg,
            TypographyLevel::TitleSm => self.title_sm,
            TypographyLevel::TitleMd => self.title_md,
            TypographyLevel::TitleLg => self.title_lg,
            TypographyLevel::H1 => self.h1,
            TypographyLevel::H2 => self.h2,
            TypographyLevel::H3 => self.h3,
            TypographyLevel::H4 => self.h4,
            TypographyLevel::H5 => self.h5,
            TypographyLevel::H6 => self.h6,
            TypographyLevel::DisplayXs => self.display_xs,
            TypographyLevel::DisplaySm => self.display_sm,
            TypographyLevel::DisplayMd => self.display_md,
            TypographyLevel::DisplayLg => self.display_lg,
        }
    }

    pub fn get_mut(&mut self, level: TypographyLevel) -> &mut TypographyStyle {
        match level {
            TypographyLevel::LabelXs => &mut self.label_xs,
            TypographyLevel::LabelSm => &mut self.label_sm,
            TypographyLevel::BodyXs => &mut self.body_xs,
            TypographyLevel::BodySm => &mut self.body_sm,
            TypographyLevel::BodyMd => &mut self.body_md,
            TypographyLevel::BodyLg => &mut self.body_lg,
            TypographyLevel::TitleSm => &mut self.title_sm,
            TypographyLevel::TitleMd => &mut self.title_md,
            TypographyLevel::TitleLg => &mut self.title_lg,
            TypographyLevel::H1 => &mut self.h1,
            TypographyLevel::H2 => &mut self.h2,
            TypographyLevel::H3 => &mut self.h3,
            TypographyLevel::H4 => &mut self.h4,
            TypographyLevel::H5 => &mut self.h5,
            TypographyLevel::H6 => &mut self.h6,
            TypographyLevel::DisplayXs => &mut self.display_xs,
            TypographyLevel::DisplaySm => &mut self.display_sm,
            TypographyLevel::DisplayMd => &mut self.display_md,
            TypographyLevel::DisplayLg => &mut self.display_lg,
        }
    }
}

impl TypographyLevel {
    pub const fn style(self) -> TypographyStyle {
        TYPOGRAPHY_LEVELS.get(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Primary,
    Neutral,
    Success,
    Danger,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorValue {
    Theme(Color),
    Custom(Hsla),
}

impl From<Color> for ColorValue {
    fn from(color: Color) -> Self {
        Self::Theme(color)
    }
}

impl From<Hsla> for ColorValue {
    fn from(color: Hsla) -> Self {
        Self::Custom(color)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypographyColor {
    Primary,
    Secondary,
    Accent,
    Muted,
    Transparent,
    Inherit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TypographyColorValue {
    Theme(TypographyColor),
    Custom(Hsla),
}

impl From<TypographyColor> for TypographyColorValue {
    fn from(color: TypographyColor) -> Self {
        Self::Theme(color)
    }
}

impl From<Hsla> for TypographyColorValue {
    fn from(color: Hsla) -> Self {
        Self::Custom(color)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Plain,
    Outlined,
    Soft,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeVarColor {
    Color(Color),
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SizeValue {
    Size(Size),
    Pixels(f32),
}

impl From<Size> for SizeValue {
    fn from(size: Size) -> Self {
        Self::Size(size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Circle,
    Rounded,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeValue {
    Shape(Shape),
    Radius(f32),
}

impl From<Shape> for ShapeValue {
    fn from(shape: Shape) -> Self {
        Self::Shape(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_md_matches_the_css_baseline() {
        let style = TypographyLevel::BodyMd.style();
        assert_eq!(style.font_size, 16.0);
        assert_eq!(style.line_height, 1.4);
        assert_eq!(style.font_weight, 400.0);
    }

    #[test]
    fn label_xs_keeps_its_weight_and_tracking() {
        let style = TypographyLevel::LabelXs.style();
        assert_eq!(style.font_weight, 600.0);
        assert_eq!(style.letter_spacing_em, 0.02);
    }

    #[test]
    fn display_lg_keeps_its_tightened_line_height() {
        let style = TypographyLevel::DisplayLg.style();
        assert_eq!(style.font_size, 60.0);
        assert_eq!(style.line_height, 1.08);
    }
}
