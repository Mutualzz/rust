use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, Pixels, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, relative, size,
};
use mutualzz_ui_core::with_alpha;

use crate::accessibility::reduced_motion;
use crate::use_theme::ActiveTheme;

const BACKGROUND_ALPHA: u8 = 12;
const SHIMMER_ALPHA: u8 = 10;
const TEXT_RADIUS: f32 = 4.0;
const ROUNDED_RADIUS: f32 = 8.0;
const TEXT_HEIGHT_EM: f32 = 0.8;
const TEXT_MARGIN_EM: f32 = 0.2;
const ANIMATION_DURATION: Duration = Duration::from_millis(1600);
const ANIMATION_DELAY: Duration = Duration::from_millis(400);
const PULSE_MIN_OPACITY: f32 = 0.45;
const EASE_IN_OUT: (f32, f32, f32, f32) = (0.42, 0.0, 0.58, 1.0);
const LAST_LINE_FRACTION: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkeletonVariant {
    #[default]
    Text,
    Circular,
    Rectangular,
    Rounded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkeletonAnimation {
    #[default]
    Shimmer,
    Pulse,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SkeletonLength {
    Pixels(f32),
    Fraction(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SkeletonProps {
    pub variant: SkeletonVariant,
    pub animation: SkeletonAnimation,
    pub width: Option<SkeletonLength>,
    pub height: Option<f32>,
    pub font_size: Option<f32>,
    pub radius: Option<f32>,
    pub size: Option<f32>,
    pub lines: usize,
}

pub fn cubic_bezier(control: (f32, f32, f32, f32), progress: f32) -> f32 {
    let (x1, y1, x2, y2) = control;
    let curve = |first: f32, second: f32, parameter: f32| {
        let inverse = 1.0 - parameter;
        3.0 * inverse * inverse * parameter * first
            + 3.0 * inverse * parameter * parameter * second
            + parameter * parameter * parameter
    };
    let mut parameter = progress;
    for _ in 0..8 {
        let estimate = curve(x1, x2, parameter) - progress;
        let inverse = 1.0 - parameter;
        let slope = 3.0 * inverse * inverse * x1
            + 6.0 * inverse * parameter * (x2 - x1)
            + 3.0 * parameter * parameter * (1.0 - x2);
        if slope.abs() < 1e-6 {
            break;
        }
        parameter = (parameter - estimate / slope).clamp(0.0, 1.0);
    }
    curve(y1, y2, parameter)
}

fn cycle_fraction(started_at: Instant) -> Option<f32> {
    let elapsed = started_at.elapsed().checked_sub(ANIMATION_DELAY)?;
    let duration = ANIMATION_DURATION.as_secs_f32();
    Some((elapsed.as_secs_f32() % duration) / duration)
}

pub fn pulse_opacity(fraction: f32) -> f32 {
    if fraction < 0.5 {
        1.0 - (1.0 - PULSE_MIN_OPACITY) * cubic_bezier(EASE_IN_OUT, fraction * 2.0)
    } else {
        PULSE_MIN_OPACITY
            + (1.0 - PULSE_MIN_OPACITY) * cubic_bezier(EASE_IN_OUT, (fraction - 0.5) * 2.0)
    }
}

fn paint_shimmer(bounds: Bounds<Pixels>, color: Hsla, progress: f32, window: &mut Window) {
    let width = bounds.size.width;
    let offset = width * (progress * 2.0 - 1.0);
    let half = width / 2.0;
    let transparent = Hsla { a: 0.0, ..color };
    let first = Bounds::new(
        point(bounds.origin.x + offset, bounds.origin.y),
        size(half, bounds.size.height),
    );
    let second = Bounds::new(
        point(bounds.origin.x + offset + half, bounds.origin.y),
        size(half, bounds.size.height),
    );
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        window.paint_quad(fill(
            first,
            linear_gradient(
                90.0,
                linear_color_stop(transparent, 0.0),
                linear_color_stop(color, 1.0),
            ),
        ));
        window.paint_quad(fill(
            second,
            linear_gradient(
                90.0,
                linear_color_stop(color, 0.0),
                linear_color_stop(transparent, 1.0),
            ),
        ));
    });
}

#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    props: SkeletonProps,
    loading: bool,
    content: Option<AnyElement>,
}

impl Skeleton {
    pub fn new(id: impl Into<ElementId>, props: SkeletonProps) -> Self {
        Self {
            id: id.into(),
            props,
            loading: true,
            content: None,
        }
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn child(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.loading {
            return match self.content {
                Some(content) => content,
                None => div().into_any_element(),
            };
        }
        if self.props.lines > 1 && self.content.is_none() {
            let line_count = self.props.lines;
            let line_props = SkeletonProps {
                variant: SkeletonVariant::Text,
                lines: 1,
                width: None,
                height: None,
                size: None,
                ..self.props
            };
            return div()
                .flex()
                .flex_col()
                .map(|lines| match self.props.width {
                    Some(SkeletonLength::Pixels(width)) => lines.w(px(width)),
                    Some(SkeletonLength::Fraction(fraction)) => lines.w(relative(fraction)),
                    None => lines.w_full(),
                })
                .children((0..line_count).map(|index| {
                    Skeleton::new(
                        ElementId::NamedChild(
                            std::sync::Arc::new(self.id.clone()),
                            format!("line-{index}").into(),
                        ),
                        SkeletonProps {
                            width: (index + 1 == line_count)
                                .then_some(SkeletonLength::Fraction(LAST_LINE_FRACTION)),
                            ..line_props
                        },
                    )
                }))
                .into_any_element();
        }
        let has_content = self.content.is_some();
        let props = SkeletonProps {
            width: self
                .props
                .width
                .or(self.props.size.map(SkeletonLength::Pixels)),
            height: self.props.height.or(self.props.size),
            ..self.props
        };
        let started_at = *window
            .use_keyed_state(self.id.clone(), cx, |_window, _cx| Instant::now())
            .read(cx);
        let text_color = cx.theme().typography.colors.primary;
        let background = with_alpha(text_color, BACKGROUND_ALPHA);
        let shimmer_color = with_alpha(text_color, SHIMMER_ALPHA);
        let animation = if reduced_motion() {
            SkeletonAnimation::None
        } else {
            props.animation
        };
        let font_size = props.font_size.unwrap_or_else(|| {
            f32::from(window.text_style().font_size.to_pixels(window.rem_size()))
        });
        let fraction = (animation != SkeletonAnimation::None)
            .then(|| cycle_fraction(started_at))
            .flatten();
        let progress = fraction.map(|fraction| cubic_bezier(EASE_IN_OUT, fraction));
        if animation != SkeletonAnimation::None {
            window.request_animation_frame();
        }
        let radius = props.radius.unwrap_or(match props.variant {
            SkeletonVariant::Text => TEXT_RADIUS,
            SkeletonVariant::Rounded => ROUNDED_RADIUS,
            SkeletonVariant::Rectangular | SkeletonVariant::Circular => 0.0,
        });
        let is_text_line =
            props.variant == SkeletonVariant::Text && props.height.is_none() && !has_content;
        let pulse_opacity = match (animation, fraction) {
            (SkeletonAnimation::Pulse, Some(fraction)) => pulse_opacity(fraction),
            _ => 1.0,
        };

        div()
            .relative()
            .flex_none()
            .overflow_hidden()
            .bg(background)
            .opacity(pulse_opacity)
            .map(|skeleton| match props.width {
                Some(SkeletonLength::Pixels(width)) => skeleton.w(px(width)),
                Some(SkeletonLength::Fraction(fraction)) => skeleton.w(relative(fraction)),
                None if has_content => skeleton,
                None => skeleton.w_full(),
            })
            .map(|skeleton| match props.height {
                Some(height) => skeleton.h(px(height)),
                None if is_text_line => skeleton
                    .h(px(font_size * TEXT_HEIGHT_EM))
                    .my(px(font_size * TEXT_MARGIN_EM)),
                None => skeleton,
            })
            .map(|skeleton| {
                if props.variant == SkeletonVariant::Circular {
                    skeleton.rounded_full()
                } else {
                    skeleton.rounded(px(radius))
                }
            })
            .when(animation == SkeletonAnimation::Shimmer, |skeleton| {
                skeleton.child(
                    canvas(
                        |_bounds, _window, _cx| {},
                        move |bounds, _state, window, _cx| {
                            if let Some(progress) = progress {
                                paint_shimmer(bounds, shimmer_color, progress, window);
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .when_some(self.content, |skeleton, content| {
                skeleton.child(div().invisible().child(content))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_in_out_is_symmetric() {
        assert!((cubic_bezier(EASE_IN_OUT, 0.5) - 0.5).abs() < 1e-3);
        assert!(cubic_bezier(EASE_IN_OUT, 0.0).abs() < 1e-6);
        assert!((cubic_bezier(EASE_IN_OUT, 1.0) - 1.0).abs() < 1e-6);
        assert!(cubic_bezier(EASE_IN_OUT, 0.25) < 0.25);
    }
}
