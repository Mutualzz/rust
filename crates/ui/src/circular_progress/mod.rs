use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, Bounds, ElementId, Hsla, LineCap, PathBuilder, PathStyle, Pixels,
    Point, SharedString, StrokeOptions, Window, canvas, div, point, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, resolve_color, resolve_size,
    with_alpha,
};

use crate::typography::StyledTypography;
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 32.0;
const MEDIUM_SIZE: f32 = 40.0;
const LARGE_SIZE: f32 = 48.0;
const MIN_STROKE: f32 = 2.0;
const STROKE_RATIO: f32 = 0.1;
const CONTENT_PADDING: f32 = 8.0;
const INDETERMINATE_SWEEP: f32 = 0.25;
const SPIN_DURATION: Duration = Duration::from_secs(1);
const REDUCED_SPIN_DURATION: Duration = Duration::from_millis(2400);
const ARC_SEGMENT_RADIANS: f32 = 0.06;
const SOLID_TRACK_ALPHA: u8 = 50;
const SOFT_TRACK_ALPHA: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularProgressProps {
    pub size: SizeValue,
    pub variant: Variant,
    pub color: ColorValue,
    pub determinate: bool,
    pub value: f32,
}

impl Default for CircularProgressProps {
    fn default() -> Self {
        Self {
            size: SizeValue::Size(Size::Md),
            variant: Variant::Soft,
            color: ColorValue::Theme(Color::Primary),
            determinate: false,
            value: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleGeometry {
    pub diameter: f32,
    pub stroke: f32,
    pub radius: f32,
}

pub fn circle_geometry(size: SizeValue, content_diameter: f32) -> CircleGeometry {
    let base = resolve_size(size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
    let stroke = (base * STROKE_RATIO).max(MIN_STROKE);
    let diameter = if content_diameter > 0.0 {
        content_diameter + stroke + CONTENT_PADDING * 2.0
    } else {
        base
    };
    CircleGeometry {
        diameter,
        stroke,
        radius: (diameter - stroke) / 2.0,
    }
}

fn stroke_arc(
    bounds: Bounds<Pixels>,
    radius: f32,
    stroke: f32,
    start: f32,
    sweep: f32,
    color: Hsla,
    window: &mut Window,
) {
    if sweep <= 0.0 {
        return;
    }
    let center = bounds.center();
    let segments = ((sweep / ARC_SEGMENT_RADIANS).ceil() as usize).max(2);
    let at = |angle: f32| -> Point<Pixels> {
        point(
            center.x + px(radius * angle.cos()),
            center.y + px(radius * angle.sin()),
        )
    };
    let mut builder =
        PathBuilder::stroke(px(stroke)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: stroke,
            line_cap: LineCap::Round,
            ..StrokeOptions::default()
        }));
    builder.move_to(at(start));
    for step in 1..=segments {
        builder.line_to(at(start + sweep * step as f32 / segments as f32));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

#[derive(IntoElement)]
pub struct CircularProgress {
    id: ElementId,
    props: CircularProgressProps,
    label: Option<(SharedString, TypographyLevel)>,
}

impl CircularProgress {
    pub fn new(id: impl Into<ElementId>, props: CircularProgressProps) -> Self {
        Self {
            id: id.into(),
            props,
            label: None,
        }
    }

    pub fn label(mut self, text: impl Into<SharedString>, level: TypographyLevel) -> Self {
        self.label = Some((text.into(), level));
        self
    }
}

impl RenderOnce for CircularProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let content_diameter = self
            .label
            .as_ref()
            .map(|(text, level)| {
                let style = crate::theme_provider::typography_levels()
                    .map_or_else(|| level.style(), |levels| levels.get(*level));
                let run = window.text_style().to_run(text.len());
                let width = window
                    .text_system()
                    .shape_line(text.clone(), px(style.font_size), &[run], None)
                    .width;
                f32::from(width).max(style.font_size * style.line_height)
            })
            .unwrap_or(0.0);
        let geometry = circle_geometry(props.size, content_diameter);
        let base = resolve_color(props.color, cx.theme());
        let track = match props.variant {
            Variant::Solid => Some(with_alpha(base, SOLID_TRACK_ALPHA)),
            Variant::Soft => Some(with_alpha(base, SOFT_TRACK_ALPHA)),
            Variant::Plain | Variant::Outlined => None,
        };
        let outlined = props.variant == Variant::Outlined;
        let determinate = props.determinate;
        let fraction = props.value.clamp(0.0, 100.0) / 100.0;
        let radius = geometry.radius;
        let stroke = geometry.stroke;
        let spin_duration = if crate::reduced_motion() {
            REDUCED_SPIN_DURATION
        } else {
            SPIN_DURATION
        };

        let rings = move |rotation: f32| {
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, (), window, _cx| {
                    if let Some(track) = track {
                        stroke_arc(bounds, radius, stroke, 0.0, TAU, track, window);
                    }
                    let start = -FRAC_PI_2 + rotation * TAU;
                    let sweep = if determinate {
                        fraction * TAU
                    } else {
                        INDETERMINATE_SWEEP * TAU
                    };
                    stroke_arc(bounds, radius, stroke, start, sweep, base, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(geometry.diameter))
            .when(outlined, |progress| {
                progress
                    .child(
                        div()
                            .absolute()
                            .top(px(stroke / 2.0))
                            .left(px(stroke / 2.0))
                            .right(px(stroke / 2.0))
                            .bottom(px(stroke / 2.0))
                            .rounded_full()
                            .border_1()
                            .border_color(base),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(-1.0))
                            .left(px(-1.0))
                            .right(px(-1.0))
                            .bottom(px(-1.0))
                            .rounded_full()
                            .border_1()
                            .border_color(base),
                    )
            })
            .map(|progress| {
                if determinate {
                    progress.child(rings(0.0))
                } else {
                    progress.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .with_animation(
                                self.id,
                                Animation::new(spin_duration).repeat(),
                                move |spinner, delta| spinner.child(rings(delta)),
                            ),
                    )
                }
            })
            .when_some(self.label, |progress, (text, level)| {
                progress.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(CONTENT_PADDING))
                        .child(div().typography(level).child(text)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_spinners_use_the_size_map_and_a_tenth_for_the_stroke() {
        let geometry = circle_geometry(SizeValue::Size(Size::Md), 0.0);
        assert_eq!(geometry.diameter, 40.0);
        assert_eq!(geometry.stroke, 4.0);
        assert_eq!(geometry.radius, 18.0);
        assert_eq!(circle_geometry(SizeValue::Size(Size::Sm), 0.0).stroke, 3.2);
    }

    #[test]
    fn content_grows_the_circle_like_ui_web() {
        let geometry = circle_geometry(SizeValue::Size(Size::Md), 20.0);
        assert_eq!(geometry.diameter, 20.0 + 4.0 + 16.0);
    }
}
