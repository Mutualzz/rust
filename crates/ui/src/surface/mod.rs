use std::panic::Location;

use gpui::{
    A11ySubtreeBuilder, AbsoluteLength, AnyElement, App, Background, Bounds, BoxShadow, Corners,
    Div, Element, ElementId, GlobalElementId, Hsla, InspectorElementId, InteractiveElement,
    Interactivity, LayoutId, ParentElement, Pixels, Refineable, Role, StyleRefinement, Styled,
    Window, fill, linear_color_stop, linear_gradient, point, size,
};
use mutualzz_ui_core::{GradientFill, GradientFillStop, ResolvedColorLike};

const HORIZONTAL_ANGLE: f32 = 90.0;
const VERTICAL_ANGLE: f32 = 180.0;
const ANGLE_TOLERANCE: f32 = 0.5;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceLayers {
    pub shadow: Option<BoxShadow>,
    pub background: Option<Hsla>,
    pub gradient: Option<GradientFill>,
    pub window_fixed: bool,
    pub overlay: Option<Hsla>,
    pub inset_shadows: Vec<BoxShadow>,
}

impl From<ResolvedColorLike> for SurfaceLayers {
    fn from(color: ResolvedColorLike) -> Self {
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

struct PaintedLayers {
    shadow: Option<BoxShadow>,
    background: Option<Hsla>,
    gradient: GradientFill,
    window_fixed: bool,
    overlay: Option<Hsla>,
    inset_shadows: Vec<BoxShadow>,
}

pub struct Surface {
    element: Div,
    painted: Option<PaintedLayers>,
}

pub fn surface(element: Div, layers: SurfaceLayers) -> Surface {
    match layers.gradient {
        Some(gradient) => Surface {
            element,
            painted: Some(PaintedLayers {
                shadow: layers.shadow,
                background: layers.background,
                gradient,
                window_fixed: layers.window_fixed,
                overlay: layers.overlay,
                inset_shadows: layers.inset_shadows,
            }),
        },
        None => {
            let mut element = element;
            if let Some(background) = layers.background {
                element = element.bg(background);
            }
            if let Some(shadow) = layers.shadow {
                element = element.shadow(vec![shadow]);
            }
            Surface {
                element,
                painted: None,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum GradientAxis {
    Horizontal,
    Vertical,
}

fn gradient_axis(angle_degrees: f32) -> Option<(GradientAxis, bool)> {
    let angle = angle_degrees.rem_euclid(360.0);
    let near = |target: f32| (angle - target).abs() < ANGLE_TOLERANCE;
    if near(90.0) {
        Some((GradientAxis::Horizontal, false))
    } else if near(270.0) {
        Some((GradientAxis::Horizontal, true))
    } else if near(180.0) {
        Some((GradientAxis::Vertical, false))
    } else if near(0.0) || near(360.0) {
        Some((GradientAxis::Vertical, true))
    } else {
        None
    }
}

fn normalized_stops(stops: &[GradientFillStop], reversed: bool) -> Vec<GradientFillStop> {
    let mut normalized: Vec<GradientFillStop> = Vec::with_capacity(stops.len() + 2);
    let mut previous_position = 0.0_f32;
    for stop in stops {
        let position = stop.position.clamp(0.0, 1.0).max(previous_position);
        previous_position = position;
        normalized.push(GradientFillStop {
            color: stop.color,
            position,
        });
    }
    if let Some(first) = normalized.first().copied()
        && first.position > 0.0
    {
        normalized.insert(
            0,
            GradientFillStop {
                color: first.color,
                position: 0.0,
            },
        );
    }
    if let Some(last) = normalized.last().copied()
        && last.position < 1.0
    {
        normalized.push(GradientFillStop {
            color: last.color,
            position: 1.0,
        });
    }
    if reversed {
        normalized.reverse();
        for stop in &mut normalized {
            stop.position = 1.0 - stop.position;
        }
    }
    normalized
}

fn segment_background(from: Hsla, to: Hsla, axis: GradientAxis) -> Background {
    if from == to {
        return from.into();
    }
    let angle = match axis {
        GradientAxis::Horizontal => HORIZONTAL_ANGLE,
        GradientAxis::Vertical => VERTICAL_ANGLE,
    };
    linear_gradient(
        angle,
        linear_color_stop(from, 0.0),
        linear_color_stop(to, 1.0),
    )
}

fn segment_corners(
    corner_radii: Corners<Pixels>,
    axis: GradientAxis,
    is_first: bool,
    is_last: bool,
) -> Corners<Pixels> {
    let zero = Pixels::ZERO;
    match axis {
        GradientAxis::Horizontal => Corners {
            top_left: if is_first {
                corner_radii.top_left
            } else {
                zero
            },
            bottom_left: if is_first {
                corner_radii.bottom_left
            } else {
                zero
            },
            top_right: if is_last {
                corner_radii.top_right
            } else {
                zero
            },
            bottom_right: if is_last {
                corner_radii.bottom_right
            } else {
                zero
            },
        },
        GradientAxis::Vertical => Corners {
            top_left: if is_first {
                corner_radii.top_left
            } else {
                zero
            },
            top_right: if is_first {
                corner_radii.top_right
            } else {
                zero
            },
            bottom_left: if is_last {
                corner_radii.bottom_left
            } else {
                zero
            },
            bottom_right: if is_last {
                corner_radii.bottom_right
            } else {
                zero
            },
        },
    }
}

fn window_slice(
    stops: &[GradientFillStop],
    start: f32,
    length: f32,
    total: f32,
) -> Vec<GradientFillStop> {
    if total <= 0.0 || length <= 0.0 {
        return stops.to_vec();
    }
    let from = (start / total).clamp(0.0, 1.0);
    let to = ((start + length) / total).clamp(0.0, 1.0);
    if to <= from {
        return stops.to_vec();
    }
    let window_gradient = GradientFill {
        angle_degrees: 90.0,
        stops: stops.to_vec(),
    };
    let edge = |position: f32, local: f32| {
        window_gradient
            .sample(position)
            .map(|color| GradientFillStop {
                color,
                position: local,
            })
    };
    let mut slice: Vec<GradientFillStop> = Vec::with_capacity(stops.len() + 2);
    slice.extend(edge(from, 0.0));
    slice.extend(
        stops
            .iter()
            .filter(|stop| stop.position > from && stop.position < to)
            .map(|stop| GradientFillStop {
                color: stop.color,
                position: (stop.position - from) / (to - from),
            }),
    );
    slice.extend(edge(to, 1.0));
    slice
}

fn paint_gradient(
    bounds: Bounds<Pixels>,
    corner_radii: Corners<Pixels>,
    gradient: &GradientFill,
    window_fixed: bool,
    window: &mut Window,
) {
    let Some((axis, reversed)) = gradient_axis(gradient.angle_degrees) else {
        let (Some(first), Some(last)) = (gradient.stops.first(), gradient.stops.last()) else {
            return;
        };
        window.paint_quad(
            fill(
                bounds,
                linear_gradient(
                    gradient.angle_degrees,
                    linear_color_stop(first.color, 0.0),
                    linear_color_stop(last.color, 1.0),
                ),
            )
            .corner_radii(corner_radii),
        );
        return;
    };
    let mut stops = normalized_stops(&gradient.stops, reversed);
    if window_fixed {
        let viewport = window.viewport_size();
        let (start, length, total) = match axis {
            GradientAxis::Horizontal => (
                f32::from(bounds.origin.x),
                f32::from(bounds.size.width),
                f32::from(viewport.width),
            ),
            GradientAxis::Vertical => (
                f32::from(bounds.origin.y),
                f32::from(bounds.size.height),
                f32::from(viewport.height),
            ),
        };
        stops = window_slice(&stops, start, length, total);
    }
    let extent = match axis {
        GradientAxis::Horizontal => bounds.size.width,
        GradientAxis::Vertical => bounds.size.height,
    };
    for pair in stops.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if end.position <= start.position {
            continue;
        }
        let offset = extent * start.position;
        let length = extent * (end.position - start.position);
        let segment_bounds = match axis {
            GradientAxis::Horizontal => Bounds::new(
                point(bounds.origin.x + offset, bounds.origin.y),
                size(length, bounds.size.height),
            ),
            GradientAxis::Vertical => Bounds::new(
                point(bounds.origin.x, bounds.origin.y + offset),
                size(bounds.size.width, length),
            ),
        };
        window.paint_quad(
            fill(
                segment_bounds,
                segment_background(start.color, end.color, axis),
            )
            .corner_radii(segment_corners(
                corner_radii,
                axis,
                start.position <= 0.0,
                end.position >= 1.0,
            )),
        );
    }
}

impl Surface {
    fn corner_radii(&mut self, bounds: Bounds<Pixels>, window: &Window) -> Corners<Pixels> {
        let mut corner_radii = Corners::<AbsoluteLength>::default();
        corner_radii.refine(&self.element.style().corner_radii);
        corner_radii
            .to_pixels(window.rem_size())
            .clamp_radii_for_quad_size(bounds.size)
    }

    fn paint_layers(&mut self, bounds: Bounds<Pixels>, window: &mut Window) {
        let corner_radii = self.corner_radii(bounds, window);
        let opacity = self.element.style().opacity.unwrap_or(1.0);
        let Some(painted) = &self.painted else {
            return;
        };
        let fade = |color: Hsla| Hsla {
            a: color.a * opacity,
            ..color
        };
        if let Some(shadow) = &painted.shadow {
            let shadow = BoxShadow {
                color: fade(shadow.color),
                ..shadow.clone()
            };
            window.paint_drop_shadows(bounds, corner_radii, std::slice::from_ref(&shadow));
        }
        if let Some(background) = painted.background {
            window.paint_quad(fill(bounds, fade(background)).corner_radii(corner_radii));
        }
        let gradient = painted.gradient.clone().map_colors(fade);
        paint_gradient(
            bounds,
            corner_radii,
            &gradient,
            painted.window_fixed,
            window,
        );
        if let Some(overlay) = painted.overlay {
            window.paint_quad(fill(bounds, fade(overlay)).corner_radii(corner_radii));
        }
        if !painted.inset_shadows.is_empty() {
            let inset_shadows: Vec<BoxShadow> = painted
                .inset_shadows
                .iter()
                .map(|shadow| BoxShadow {
                    color: fade(shadow.color),
                    ..shadow.clone()
                })
                .collect();
            window.paint_inset_shadows(bounds, corner_radii, &inset_shadows);
        }
    }
}

impl Element for Surface {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.element)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        Element::source_location(&self.element)
    }

    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.element.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.element.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.element
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.painted.is_some() {
            self.paint_layers(bounds, window);
        }
        self.element.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }
}

impl Styled for Surface {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl InteractiveElement for Surface {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl ParentElement for Surface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_ui_core::hex;

    use super::*;

    fn stop(color: &str, position: f32) -> GradientFillStop {
        GradientFillStop {
            color: hex(color),
            position,
        }
    }

    #[test]
    fn window_slice_keeps_the_window_colors_at_the_panel_edges() {
        let stops = vec![stop("#000000", 0.0), stop("#ffffff", 1.0)];
        let slice = window_slice(&stops, 500.0, 250.0, 1000.0);
        assert_eq!(slice.len(), 2);
        assert_eq!(slice[0].position, 0.0);
        assert_eq!(slice[1].position, 1.0);
        assert!(
            (slice[0].color.l - 0.5).abs() < 0.05,
            "{:?}",
            slice[0].color
        );
        assert!(slice[1].color.l > slice[0].color.l);
        let with_middle = vec![
            stop("#000000", 0.0),
            stop("#ff0000", 0.6),
            stop("#ffffff", 1.0),
        ];
        let middle_slice = window_slice(&with_middle, 500.0, 250.0, 1000.0);
        assert_eq!(middle_slice.len(), 3);
        assert!((middle_slice[1].position - 0.4).abs() < 1e-5);
    }

    #[test]
    fn stops_are_padded_to_both_edges() {
        let stops = normalized_stops(&[stop("#000000", 0.2), stop("#FFFFFF", 0.8)], false);
        let positions: Vec<f32> = stops.iter().map(|stop| stop.position).collect();
        assert_eq!(positions, vec![0.0, 0.2, 0.8, 1.0]);
    }

    #[test]
    fn reversed_stops_mirror_positions() {
        let stops = normalized_stops(
            &[
                stop("#000000", 0.0),
                stop("#888888", 0.4),
                stop("#FFFFFF", 1.0),
            ],
            true,
        );
        let positions: Vec<f32> = stops.iter().map(|stop| stop.position).collect();
        assert!((positions[1] - 0.6).abs() < 1e-6);
        assert_eq!(stops[0].color, hex("#FFFFFF"));
    }

    #[test]
    fn theme_angles_map_to_axes() {
        assert!(gradient_axis(90.0) == Some((GradientAxis::Horizontal, false)));
        assert!(gradient_axis(180.0) == Some((GradientAxis::Vertical, false)));
        assert!(gradient_axis(45.0).is_none());
    }
}
