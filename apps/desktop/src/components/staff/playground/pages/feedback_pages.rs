use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{
    ActiveTheme, CircularProgress, CircularProgressProps, LinearProgress, LinearProgressAnimation,
    LinearProgressLength, LinearProgressProps, Skeleton, SkeletonAnimation, SkeletonLength,
    SkeletonProps, SkeletonVariant, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use super::{StyleState, StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, DemoAlign, KnobValue, PLAYGROUND_COLORS, PreviewThemeMode, StyleChange, StyleValues,
    docs_page, knob_select, knob_slider, knob_switch, style_knobs,
};

const NOTICE_PADDING_Y: f32 = 3.0;
const NOTICE_PADDING_X: f32 = 4.0;
const NOTICE_RADIUS: f32 = 10.0;
const NOTICE_SOFT_ALPHA: u8 = 40;
const VALUE_MAX: f32 = 100.0;
const LINEAR_PLAYGROUND_LENGTH: f32 = 280.0;
const DETERMINATE_VALUES: [f32; 4] = [25.0, 50.0, 75.0, 100.0];
const COMPOSED_WIDTH: f32 = 320.0;
const COMPOSED_AVATAR: f32 = 48.0;
const COMPOSED_TITLE_FRACTION: f32 = 0.6;
const COMPOSED_LINES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MotionEffect {
    Skeleton,
    Progress,
}

impl MotionEffect {
    fn description(self) -> &'static str {
        match self {
            Self::Skeleton => {
                "Skeleton turns its shimmer and pulse off completely, so every animation option looks like none."
            }
            Self::Progress => {
                "Indeterminate spinners turn at 2.4s per rotation instead of 1s, and indeterminate bars stop sliding and gently pulse in place."
            }
        }
    }
}

fn reduced_motion_notice(effect: MotionEffect, cx: &App) -> Option<AnyElement> {
    if !mutualzz_ui::reduced_motion() {
        return None;
    }
    let warning = cx.theme().colors.warning;
    Some(
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(warning)
            .bg(with_alpha(warning, NOTICE_SOFT_ALPHA))
            .py(theme_spacing(NOTICE_PADDING_Y))
            .px(theme_spacing(NOTICE_PADDING_X))
            .rounded(px(NOTICE_RADIUS))
            .child(format!(
                "Reduced motion is active because Reduced motion is on in the app's Appearance settings. {}",
                effect.description()
            ))
            .into_any_element(),
    )
}

fn with_notice(effect: MotionEffect, demos: Vec<AnyElement>, cx: &App) -> Vec<AnyElement> {
    reduced_motion_notice(effect, cx)
        .into_iter()
        .chain(demos)
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct ProgressKnobs {
    style: StyleState,
    determinate: bool,
    value: f32,
    animation: LinearProgressAnimation,
}

impl StyledKnobs for ProgressKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

fn progress_knobs(
    id: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ProgressKnobs> {
    window.use_keyed_state(id, cx, |_window, _cx| ProgressKnobs {
        style: StyleState {
            variant: Variant::Soft,
            color: Color::Primary,
            size: Size::Md,
        },
        determinate: false,
        value: 60.0,
        animation: LinearProgressAnimation::Slide,
    })
}

fn determinate_knobs(
    prefix: &'static str,
    state: &gpui::Entity<ProgressKnobs>,
    cx: &App,
) -> Vec<AnyElement> {
    let knobs = *state.read(cx);
    let value_state = state.clone();
    vec![
        knob_switch(
            format!("{prefix}-determinate"),
            "determinate",
            knobs.determinate,
            flag_handler(state, |knobs| &mut knobs.determinate),
            cx,
        ),
        knob_slider(
            format!("{prefix}-value"),
            "value",
            knobs.value,
            0.0,
            VALUE_MAX,
            move |value, _window, cx| set_knobs(&value_state, cx, |knobs| knobs.value = value),
            cx,
        ),
    ]
}

pub(super) fn circular_progress_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = progress_knobs("playground-circular-progress-knobs", window, cx);
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-circular-progress",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    knob_elements.extend(determinate_knobs(
        "playground-circular-progress",
        &state,
        cx,
    ));

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    CircularProgress::new(
                        "playground-circular-progress-preview",
                        CircularProgressProps {
                            variant: knobs.style.variant,
                            color: knobs.style.color.into(),
                            size: SizeValue::Size(knobs.style.size),
                            determinate: knobs.determinate,
                            value: knobs.value,
                        },
                    )
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Colors").render(
            preview,
            |_window, _cx| {
                PLAYGROUND_COLORS
                    .iter()
                    .map(|color| {
                        CircularProgress::new(
                            SharedString::from(format!(
                                "playground-circular-progress-color-{}",
                                color.knob_name()
                            )),
                            CircularProgressProps {
                                color: (*color).into(),
                                ..CircularProgressProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Determinate").render(
            preview,
            |_window, _cx| {
                DETERMINATE_VALUES
                    .iter()
                    .map(|value| {
                        CircularProgress::new(
                            SharedString::from(format!(
                                "playground-circular-progress-determinate-{value}"
                            )),
                            CircularProgressProps {
                                determinate: true,
                                value: *value,
                                ..CircularProgressProps::default()
                            },
                        )
                        .label(format!("{value}%"), TypographyLevel::BodyXs)
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "CircularProgress",
        "Spinner for work that's running. Make it determinate when you know how far along it is.",
        with_notice(MotionEffect::Progress, demos, cx),
        cx,
    )
}

impl KnobValue for LinearProgressAnimation {
    fn knob_name(self) -> &'static str {
        match self {
            LinearProgressAnimation::Slide => "slide",
            LinearProgressAnimation::Wave => "wave",
            LinearProgressAnimation::Bounce => "bounce",
            LinearProgressAnimation::ScaleInOut => "scale-in-out",
        }
    }
}

const LINEAR_ANIMATIONS: [LinearProgressAnimation; 4] = [
    LinearProgressAnimation::Slide,
    LinearProgressAnimation::Wave,
    LinearProgressAnimation::Bounce,
    LinearProgressAnimation::ScaleInOut,
];

pub(super) fn linear_progress_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = progress_knobs("playground-linear-progress-knobs", window, cx);
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-linear-progress",
        StyleValues {
            variant: Some(knobs.style.variant),
            color: Some(knobs.style.color),
            ..StyleValues::default()
        },
        style_handler(&state),
        cx,
    );
    let animation_state = state.clone();
    knob_elements.push(knob_select(
        "playground-linear-progress-animation",
        "animation",
        knobs.animation,
        &LINEAR_ANIMATIONS,
        move |animation, _window, cx| {
            set_knobs(&animation_state, cx, |knobs| knobs.animation = animation)
        },
        cx,
    ));
    knob_elements.extend(determinate_knobs("playground-linear-progress", &state, cx));

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                let props = LinearProgressProps {
                    length: LinearProgressLength::Size(SizeValue::Pixels(LINEAR_PLAYGROUND_LENGTH)),
                    variant: knobs.style.variant,
                    color: knobs.style.color.into(),
                    value: knobs.value,
                    ..LinearProgressProps::default()
                };
                let bar = if knobs.determinate {
                    LinearProgress::determinate(props)
                } else {
                    LinearProgress::indeterminate(
                        "playground-linear-progress-preview",
                        props,
                        knobs.animation,
                    )
                };
                vec![bar.into_any_element()]
            },
            window,
            cx,
        ),
        Demo::new("Animations").align(DemoAlign::Start).render(
            preview,
            |_window, cx| {
                let muted = cx.theme().typography.colors.muted;
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.0))
                        .w_full()
                        .children(LINEAR_ANIMATIONS.iter().map(|animation| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.5))
                                .child(
                                    div()
                                        .typography(TypographyLevel::LabelXs)
                                        .text_color(muted)
                                        .child(animation.knob_name()),
                                )
                                .child(LinearProgress::indeterminate(
                                    SharedString::from(format!(
                                        "playground-linear-progress-animation-{}",
                                        animation.knob_name()
                                    )),
                                    LinearProgressProps {
                                        length: LinearProgressLength::Fraction(1.0),
                                        ..LinearProgressProps::default()
                                    },
                                    *animation,
                                ))
                        }))
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "LinearProgress",
        "Bar for progress across a page or inside a card.",
        with_notice(MotionEffect::Progress, demos, cx),
        cx,
    )
}

impl KnobValue for SkeletonVariant {
    fn knob_name(self) -> &'static str {
        match self {
            SkeletonVariant::Text => "text",
            SkeletonVariant::Circular => "circular",
            SkeletonVariant::Rectangular => "rectangular",
            SkeletonVariant::Rounded => "rounded",
        }
    }
}

const SKELETON_VARIANTS: [SkeletonVariant; 4] = [
    SkeletonVariant::Text,
    SkeletonVariant::Circular,
    SkeletonVariant::Rectangular,
    SkeletonVariant::Rounded,
];

impl KnobValue for SkeletonAnimation {
    fn knob_name(self) -> &'static str {
        match self {
            SkeletonAnimation::Shimmer => "shimmer",
            SkeletonAnimation::Pulse => "pulse",
            SkeletonAnimation::None => "none",
        }
    }
}

const SKELETON_ANIMATIONS: [SkeletonAnimation; 3] = [
    SkeletonAnimation::Shimmer,
    SkeletonAnimation::Pulse,
    SkeletonAnimation::None,
];

#[derive(Debug, Clone, Copy)]
struct SkeletonKnobs {
    variant: SkeletonVariant,
    animation: SkeletonAnimation,
    loading: bool,
}

pub(super) fn skeleton_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-skeleton-knobs", cx, |_window, _cx| {
        SkeletonKnobs {
            variant: SkeletonVariant::Rounded,
            animation: SkeletonAnimation::Shimmer,
            loading: true,
        }
    });
    let knobs = *state.read(cx);
    let variant_state = state.clone();
    let animation_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-skeleton-variant",
            "variant",
            knobs.variant,
            &SKELETON_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
        knob_select(
            "playground-skeleton-animation",
            "animation",
            knobs.animation,
            &SKELETON_ANIMATIONS,
            move |animation, _window, cx| {
                set_knobs(&animation_state, cx, |knobs| knobs.animation = animation)
            },
            cx,
        ),
        knob_switch(
            "playground-skeleton-loading",
            "loading",
            knobs.loading,
            flag_handler(&state, |knobs| &mut knobs.loading),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    Skeleton::new(
                        "playground-skeleton-preview",
                        SkeletonProps {
                            variant: knobs.variant,
                            animation: knobs.animation,
                            ..SkeletonProps::default()
                        },
                    )
                    .loading(knobs.loading)
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .child("Content has loaded."),
                    )
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Composed")
            .description("A placeholder for a profile row.")
            .align(DemoAlign::Start)
            .render(
                preview,
                |_window, _cx| {
                    vec![
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .w(px(COMPOSED_WIDTH))
                            .child(Skeleton::new(
                                "playground-skeleton-composed-avatar",
                                SkeletonProps {
                                    variant: SkeletonVariant::Circular,
                                    size: Some(COMPOSED_AVATAR),
                                    ..SkeletonProps::default()
                                },
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(theme_spacing(0.75))
                                    .child(Skeleton::new(
                                        "playground-skeleton-composed-title",
                                        SkeletonProps {
                                            width: Some(SkeletonLength::Fraction(
                                                COMPOSED_TITLE_FRACTION,
                                            )),
                                            ..SkeletonProps::default()
                                        },
                                    ))
                                    .child(Skeleton::new(
                                        "playground-skeleton-composed-lines",
                                        SkeletonProps {
                                            lines: COMPOSED_LINES,
                                            ..SkeletonProps::default()
                                        },
                                    )),
                            )
                            .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Skeleton",
        "Placeholder shaped like the content that's loading. With children, loading=false shows the real content.",
        with_notice(MotionEffect::Skeleton, demos, cx),
        cx,
    )
}
