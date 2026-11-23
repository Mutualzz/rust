use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, DefiniteLength, ElementId, Window, div, prelude::*, px, relative,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, Variant, resolve_color, resolve_size, with_alpha,
};

use crate::use_theme::ActiveTheme;

const SMALL_THICKNESS: f32 = 4.0;
const MEDIUM_THICKNESS: f32 = 6.0;
const LARGE_THICKNESS: f32 = 8.0;
const SMALL_LENGTH: f32 = 100.0;
const MEDIUM_LENGTH: f32 = 140.0;
const LARGE_LENGTH: f32 = 180.0;
const RADIUS: f32 = 8.0;
const CYCLE: Duration = Duration::from_millis(1500);
const BREATHE_CYCLE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinearProgressAnimation {
    Slide,
    Wave,
    #[default]
    Bounce,
    ScaleInOut,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarFrame {
    pub left: f32,
    pub width: f32,
    pub opacity: f32,
}

fn mirrored(progress: f32, from: f32, to: f32) -> f32 {
    let half = if progress < 0.5 {
        progress * 2.0
    } else {
        (1.0 - progress) * 2.0
    };
    from + (to - from) * crate::css_ease_in_out(half)
}

fn segmented(progress: f32, start: f32, middle: f32, end: f32) -> f32 {
    if progress < 0.5 {
        start + (middle - start) * crate::css_ease_in_out(progress * 2.0)
    } else {
        middle + (end - middle) * crate::css_ease_in_out((progress - 0.5) * 2.0)
    }
}

pub fn indeterminate_frame(
    animation: LinearProgressAnimation,
    progress: f32,
    reduced_motion: bool,
) -> BarFrame {
    if reduced_motion {
        return BarFrame {
            left: 0.0,
            width: 1.0,
            opacity: mirrored(progress, 0.35, 0.85),
        };
    }
    match animation {
        LinearProgressAnimation::Slide => BarFrame {
            left: segmented(progress, -0.5, 0.25, 1.0),
            width: 0.4,
            opacity: 1.0,
        },
        LinearProgressAnimation::Bounce => BarFrame {
            left: mirrored(progress, 0.0, 0.7),
            width: 0.3,
            opacity: 1.0,
        },
        LinearProgressAnimation::Wave => {
            let translate = segmented(progress, -1.0, 0.5, 1.0);
            let scale = mirrored(progress, 0.8, 1.0);
            BarFrame {
                left: translate + (1.0 - scale) / 2.0,
                width: scale,
                opacity: mirrored(progress, 0.5, 1.0),
            }
        }
        LinearProgressAnimation::ScaleInOut => {
            let scale = mirrored(progress, 0.5, 1.0);
            BarFrame {
                left: (1.0 - scale) / 2.0,
                width: scale,
                opacity: mirrored(progress, 0.5, 1.0),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinearProgressLength {
    Size(SizeValue),
    Fraction(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearProgressProps {
    pub thickness: SizeValue,
    pub length: LinearProgressLength,
    pub variant: Variant,
    pub color: ColorValue,
    pub value: f32,
}

impl Default for LinearProgressProps {
    fn default() -> Self {
        Self {
            thickness: SizeValue::Size(Size::Md),
            length: LinearProgressLength::Size(SizeValue::Size(Size::Md)),
            variant: Variant::Soft,
            color: ColorValue::Theme(Color::Primary),
            value: 0.0,
        }
    }
}

#[derive(IntoElement)]
pub struct LinearProgress {
    props: LinearProgressProps,
    indeterminate: Option<(ElementId, LinearProgressAnimation)>,
}

impl LinearProgress {
    pub fn determinate(props: LinearProgressProps) -> Self {
        Self {
            props,
            indeterminate: None,
        }
    }

    pub fn indeterminate(
        id: impl Into<ElementId>,
        props: LinearProgressProps,
        animation: LinearProgressAnimation,
    ) -> Self {
        Self {
            props,
            indeterminate: Some((id.into(), animation)),
        }
    }
}

impl RenderOnce for LinearProgress {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let base = resolve_color(props.color, cx.theme());
        let track = match props.variant {
            Variant::Plain | Variant::Outlined => None,
            Variant::Solid => Some(with_alpha(base, 20)),
            Variant::Soft => Some(with_alpha(base, 15)),
        };
        let width: DefiniteLength = match props.length {
            LinearProgressLength::Fraction(fraction) => relative(fraction),
            LinearProgressLength::Size(size) => px(resolve_size(
                size,
                SMALL_LENGTH,
                MEDIUM_LENGTH,
                LARGE_LENGTH,
            ))
            .into(),
        };
        div()
            .relative()
            .flex()
            .w(width)
            .h(px(resolve_size(
                props.thickness,
                SMALL_THICKNESS,
                MEDIUM_THICKNESS,
                LARGE_THICKNESS,
            )))
            .rounded(px(RADIUS))
            .overflow_hidden()
            .when_some(track, |bar, track| bar.bg(track))
            .when(props.variant == Variant::Outlined, |bar| {
                bar.border_1().border_color(base)
            })
            .map(|track| match self.indeterminate {
                None => track.child(
                    div()
                        .h_full()
                        .w(relative(props.value.clamp(0.0, 100.0) / 100.0))
                        .bg(base),
                ),
                Some((id, animation)) => {
                    let reduced_motion = crate::reduced_motion();
                    let cycle = if reduced_motion { BREATHE_CYCLE } else { CYCLE };
                    track.child(div().absolute().top_0().h_full().bg(base).with_animation(
                        id,
                        Animation::new(cycle).repeat(),
                        move |bar, delta| {
                            let frame = indeterminate_frame(animation, delta, reduced_motion);
                            bar.left(relative(frame.left))
                                .w(relative(frame.width))
                                .opacity(frame.opacity)
                        },
                    ))
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounce_travels_to_seventy_percent_and_back() {
        let start = indeterminate_frame(LinearProgressAnimation::Bounce, 0.0, false);
        let middle = indeterminate_frame(LinearProgressAnimation::Bounce, 0.5, false);
        assert_eq!((start.left, start.width), (0.0, 0.3));
        assert!((middle.left - 0.7).abs() < 0.001);
    }

    #[test]
    fn slide_runs_from_minus_half_to_the_far_edge() {
        assert!(
            (indeterminate_frame(LinearProgressAnimation::Slide, 0.0, false).left + 0.5).abs()
                < 0.001
        );
        assert!(
            (indeterminate_frame(LinearProgressAnimation::Slide, 0.5, false).left - 0.25).abs()
                < 0.001
        );
    }

    #[test]
    fn reduced_motion_breathes_a_full_width_bar() {
        let frame = indeterminate_frame(LinearProgressAnimation::Wave, 0.5, true);
        assert_eq!((frame.left, frame.width), (0.0, 1.0));
        assert!((frame.opacity - 0.85).abs() < 0.001);
    }
}
