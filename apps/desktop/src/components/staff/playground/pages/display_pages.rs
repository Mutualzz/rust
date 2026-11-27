use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{
    ActiveTheme, Avatar, AvatarProps, DividerInset, DividerOrientation, DividerProps, DividerText,
    DividerVariant, Link, LinkProps, LinkUnderline, PaperProps, StyledTypography,
    TypographyVariant, divider, divider_with_text, paper, resolve_typography_variant,
};
use mutualzz_ui_core::{
    Color, ColorValue, PaperVariant, Shape, ShapeValue, Size, SizeValue, TypographyLevel,
    theme_spacing,
};

use super::{StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::paper as app_paper;
use crate::components::staff::playground::playground_docs::{
    Demo, DemoAlign, KnobValue, PLAYGROUND_COLORS, PLAYGROUND_SIZES, PreviewThemeMode, StyleChange,
    StyleValues, capitalize, docs_page, knob_select, knob_switch, style_knobs,
};

const SAMPLE_TEXT: &str = "The quick brown fox";
const SCALE_LABEL_WIDTH: f32 = 88.0;
const VERTICAL_DIVIDER_HEIGHT: f32 = 32.0;
const DIVIDER_TEXT_PADDING: f32 = 5.0;
const PAPER_RADIUS: f32 = 12.0;
const PAPER_PLAYGROUND_SIZE: (f32, f32) = (200.0, 120.0);
const PAPER_ELEVATION_SIZE: f32 = 88.0;
const PAPER_WRAPPER_SIZE: (f32, f32) = (160.0, 88.0);
const PAPER_WRAPPER_ELEVATION: i8 = 2;

impl KnobValue for TypographyLevel {
    fn knob_name(self) -> &'static str {
        match self {
            TypographyLevel::DisplayLg => "display-lg",
            TypographyLevel::DisplayMd => "display-md",
            TypographyLevel::DisplaySm => "display-sm",
            TypographyLevel::DisplayXs => "display-xs",
            TypographyLevel::H1 => "h1",
            TypographyLevel::H2 => "h2",
            TypographyLevel::H3 => "h3",
            TypographyLevel::H4 => "h4",
            TypographyLevel::H5 => "h5",
            TypographyLevel::H6 => "h6",
            TypographyLevel::TitleLg => "title-lg",
            TypographyLevel::TitleMd => "title-md",
            TypographyLevel::TitleSm => "title-sm",
            TypographyLevel::BodyLg => "body-lg",
            TypographyLevel::BodyMd => "body-md",
            TypographyLevel::BodySm => "body-sm",
            TypographyLevel::BodyXs => "body-xs",
            TypographyLevel::LabelSm => "label-sm",
            TypographyLevel::LabelXs => "label-xs",
        }
    }
}

const TYPOGRAPHY_LEVELS: [TypographyLevel; 19] = [
    TypographyLevel::DisplayLg,
    TypographyLevel::DisplayMd,
    TypographyLevel::DisplaySm,
    TypographyLevel::DisplayXs,
    TypographyLevel::H1,
    TypographyLevel::H2,
    TypographyLevel::H3,
    TypographyLevel::H4,
    TypographyLevel::H5,
    TypographyLevel::H6,
    TypographyLevel::TitleLg,
    TypographyLevel::TitleMd,
    TypographyLevel::TitleSm,
    TypographyLevel::BodyLg,
    TypographyLevel::BodyMd,
    TypographyLevel::BodySm,
    TypographyLevel::BodyXs,
    TypographyLevel::LabelSm,
    TypographyLevel::LabelXs,
];

impl KnobValue for TypographyVariant {
    fn knob_name(self) -> &'static str {
        match self {
            TypographyVariant::None => "none",
            TypographyVariant::Solid => "solid",
            TypographyVariant::Soft => "soft",
            TypographyVariant::Outlined => "outlined",
            TypographyVariant::Plain => "plain",
        }
    }
}

const TYPOGRAPHY_VARIANTS: [TypographyVariant; 5] = [
    TypographyVariant::None,
    TypographyVariant::Solid,
    TypographyVariant::Soft,
    TypographyVariant::Outlined,
    TypographyVariant::Plain,
];

impl KnobValue for PaperVariant {
    fn knob_name(self) -> &'static str {
        match self {
            PaperVariant::Elevation => "elevation",
            PaperVariant::Solid => "solid",
            PaperVariant::Soft => "soft",
            PaperVariant::Outlined => "outlined",
            PaperVariant::Plain => "plain",
        }
    }
}

const PAPER_VARIANTS: [PaperVariant; 5] = [
    PaperVariant::Elevation,
    PaperVariant::Solid,
    PaperVariant::Soft,
    PaperVariant::Outlined,
    PaperVariant::Plain,
];

#[derive(Debug, Clone, Copy)]
struct TypographyKnobs {
    level: TypographyLevel,
    variant: TypographyVariant,
    color: Color,
}

pub(super) fn typography_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-typography-knobs", cx, |_window, _cx| {
        TypographyKnobs {
            level: TypographyLevel::BodyMd,
            variant: TypographyVariant::None,
            color: Color::Primary,
        }
    });
    let knobs = *state.read(cx);
    let level_state = state.clone();
    let variant_state = state.clone();
    let color_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-typography-level",
            "level",
            knobs.level,
            &TYPOGRAPHY_LEVELS,
            move |level, _window, cx| set_knobs(&level_state, cx, |knobs| knobs.level = level),
            cx,
        ),
        knob_select(
            "playground-typography-variant",
            "variant",
            knobs.variant,
            &TYPOGRAPHY_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
        knob_select(
            "playground-typography-color",
            "color",
            knobs.color,
            &PLAYGROUND_COLORS,
            move |color, _window, cx| set_knobs(&color_state, cx, |knobs| knobs.color = color),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let color = (knobs.variant != TypographyVariant::None)
                    .then_some(ColorValue::Theme(knobs.color));
                let styles = resolve_typography_variant(cx.theme(), knobs.variant, color);
                vec![
                    div()
                        .id("playground-typography-preview")
                        .transition(mutualzz_ui::CONTROL_TRANSITION, gpui::css_ease)
                        .typography(knobs.level)
                        .text_color(styles.text_color)
                        .when_some(styles.background, |text, background| text.bg(background))
                        .when_some(styles.border_color, |text, border_color| {
                            text.border_1().border_color(border_color)
                        })
                        .child(SAMPLE_TEXT)
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Type scale").align(DemoAlign::Start).render(
            preview,
            |_window, cx| {
                let muted = cx.theme().typography.colors.muted;
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .w_full()
                        .children(TYPOGRAPHY_LEVELS.iter().map(|level| {
                            div()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .gap(theme_spacing(2.0))
                                .child(
                                    div()
                                        .typography(TypographyLevel::LabelXs)
                                        .text_color(muted)
                                        .w(px(SCALE_LABEL_WIDTH))
                                        .flex_none()
                                        .child(level.knob_name()),
                                )
                                .child(div().typography(*level).min_w_0().child(SAMPLE_TEXT))
                        }))
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Typography",
        "All text goes through Typography so it follows the theme's type scale.",
        demos,
        cx,
    )
}

impl KnobValue for Shape {
    fn knob_name(self) -> &'static str {
        match self {
            Shape::Circle => "circle",
            Shape::Rounded => "rounded",
            Shape::Square => "square",
        }
    }
}

const AVATAR_SHAPES: [Shape; 3] = [Shape::Circle, Shape::Rounded, Shape::Square];

#[derive(Debug, Clone, Copy)]
struct AvatarKnobs {
    shape: Shape,
    size: Size,
    color: Color,
    variant: PaperVariant,
    image: bool,
}

impl StyledKnobs for AvatarKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        match change {
            StyleChange::Color(color) => self.color = color,
            StyleChange::Size(size) => self.size = size,
            StyleChange::Variant(_) => {}
        }
    }
}

pub(super) fn avatar_page(
    preview: PreviewThemeMode,
    avatar_url: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-avatar-knobs", cx, |_window, _cx| AvatarKnobs {
        shape: Shape::Circle,
        size: Size::Md,
        color: Color::Primary,
        variant: PaperVariant::Soft,
        image: true,
    });
    let knobs = *state.read(cx);
    let shape_state = state.clone();
    let variant_state = state.clone();
    let mut knob_elements = vec![
        knob_select(
            "playground-avatar-shape",
            "shape",
            knobs.shape,
            &AVATAR_SHAPES,
            move |shape, _window, cx| set_knobs(&shape_state, cx, |knobs| knobs.shape = shape),
            cx,
        ),
        knob_select(
            "playground-avatar-variant",
            "variant",
            knobs.variant,
            &PAPER_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
    ];
    knob_elements.extend(style_knobs(
        "playground-avatar",
        StyleValues {
            color: Some(knobs.color),
            size: Some(knobs.size),
            ..StyleValues::default()
        },
        style_handler(&state),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-avatar-image",
        "image",
        knobs.image,
        flag_handler(&state, |knobs| &mut knobs.image),
        cx,
    ));

    let playground_url = avatar_url.clone();
    let sizes_url = avatar_url.clone();
    let shapes_url = avatar_url;
    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    Avatar::new(
                        "playground-avatar-preview",
                        AvatarProps {
                            shape: ShapeValue::Shape(knobs.shape),
                            size: SizeValue::Size(knobs.size),
                            color: knobs.color.into(),
                            variant: knobs.variant,
                            ..AvatarProps::default()
                        },
                    )
                    .src(playground_url.filter(|_| knobs.image))
                    .alt("Avatar")
                    .content("MZ")
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Sizes").render(
            preview,
            move |_window, _cx| {
                PLAYGROUND_SIZES
                    .iter()
                    .map(|size| {
                        Avatar::new(
                            SharedString::from(format!(
                                "playground-avatar-size-{}",
                                size.knob_name()
                            )),
                            AvatarProps {
                                size: SizeValue::Size(*size),
                                ..AvatarProps::default()
                            },
                        )
                        .src(sizes_url.clone())
                        .alt(size.knob_name())
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Shapes").render(
            preview,
            move |_window, _cx| {
                AVATAR_SHAPES
                    .iter()
                    .map(|shape| {
                        Avatar::new(
                            SharedString::from(format!(
                                "playground-avatar-shape-{}",
                                shape.knob_name()
                            )),
                            AvatarProps {
                                shape: ShapeValue::Shape(*shape),
                                ..AvatarProps::default()
                            },
                        )
                        .src(shapes_url.clone())
                        .alt(shape.knob_name())
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Initials").render(
            preview,
            |_window, _cx| {
                PLAYGROUND_COLORS
                    .iter()
                    .map(|color| {
                        Avatar::new(
                            SharedString::from(format!(
                                "playground-avatar-initials-{}",
                                color.knob_name()
                            )),
                            AvatarProps {
                                color: (*color).into(),
                                variant: PaperVariant::Soft,
                                ..AvatarProps::default()
                            },
                        )
                        .content(color.knob_name()[..2].to_uppercase())
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Avatar",
        "Shows a user's picture, or initials when there's no image.",
        demos,
        cx,
    )
}

impl KnobValue for DividerVariant {
    fn knob_name(self) -> &'static str {
        match self {
            DividerVariant::Solid => "solid",
            DividerVariant::Dashed => "dashed",
            DividerVariant::Dotted => "dotted",
            DividerVariant::Double => "double",
        }
    }
}

const DIVIDER_VARIANTS: [DividerVariant; 4] = [
    DividerVariant::Solid,
    DividerVariant::Dashed,
    DividerVariant::Dotted,
    DividerVariant::Double,
];

impl KnobValue for DividerInset {
    fn knob_name(self) -> &'static str {
        match self {
            DividerInset::None => "none",
            DividerInset::HalfStart => "half-start",
            DividerInset::HalfEnd => "half-end",
            DividerInset::Start => "start",
            DividerInset::End => "end",
        }
    }
}

const DIVIDER_INSETS: [DividerInset; 5] = [
    DividerInset::None,
    DividerInset::HalfStart,
    DividerInset::HalfEnd,
    DividerInset::Start,
    DividerInset::End,
];

#[derive(Debug, Clone, Copy)]
struct DividerKnobs {
    variant: DividerVariant,
    inset: DividerInset,
    text: bool,
}

fn small_text(text: &'static str) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .child(text)
        .into_any_element()
}

pub(super) fn divider_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-divider-knobs", cx, |_window, _cx| {
        DividerKnobs {
            variant: DividerVariant::Solid,
            inset: DividerInset::None,
            text: false,
        }
    });
    let knobs = *state.read(cx);
    let variant_state = state.clone();
    let inset_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-divider-variant",
            "variant",
            knobs.variant,
            &DIVIDER_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
        knob_select(
            "playground-divider-inset",
            "inset",
            knobs.inset,
            &DIVIDER_INSETS,
            move |inset, _window, cx| set_knobs(&inset_state, cx, |knobs| knobs.inset = inset),
            cx,
        ),
        knob_switch(
            "playground-divider-text",
            "text",
            knobs.text,
            flag_handler(&state, |knobs| &mut knobs.text),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let props = DividerProps {
                    variant: knobs.variant,
                    inset: knobs.inset,
                    ..DividerProps::default()
                };
                let line = if knobs.text {
                    divider_with_text(
                        props,
                        DividerText {
                            text: "OR".into(),
                            color: mutualzz_ui::DividerColor::Theme(Color::Neutral),
                            padding: DIVIDER_TEXT_PADDING,
                            level: TypographyLevel::BodyMd,
                            font_weight: gpui::FontWeight::NORMAL,
                        },
                        cx,
                    )
                } else {
                    divider(props, cx)
                };
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.0))
                        .w_full()
                        .child(small_text("Above the line"))
                        .child(line)
                        .child(small_text("Below the line"))
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Vertical").render(
            preview,
            |_window, cx| {
                let vertical = || {
                    divider(
                        DividerProps {
                            orientation: DividerOrientation::Vertical,
                            ..DividerProps::default()
                        },
                        cx,
                    )
                };
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .h(px(VERTICAL_DIVIDER_HEIGHT))
                        .child(small_text("Edit"))
                        .child(vertical())
                        .child(small_text("Share"))
                        .child(vertical())
                        .child(small_text("Delete"))
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Divider",
        "A thin line that separates groups of content.",
        demos,
        cx,
    )
}

impl KnobValue for LinkUnderline {
    fn knob_name(self) -> &'static str {
        match self {
            LinkUnderline::Hover => "hover",
            LinkUnderline::Always => "always",
            LinkUnderline::None => "none",
        }
    }
}

const LINK_UNDERLINES: [LinkUnderline; 3] = [
    LinkUnderline::Hover,
    LinkUnderline::Always,
    LinkUnderline::None,
];

#[derive(Debug, Clone, Copy)]
struct LinkKnobs {
    underline: LinkUnderline,
    variant: TypographyVariant,
    color: Color,
    disabled: bool,
}

pub(super) fn link_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-link-knobs", cx, |_window, _cx| LinkKnobs {
        underline: LinkUnderline::Hover,
        variant: TypographyVariant::None,
        color: Color::Primary,
        disabled: false,
    });
    let knobs = *state.read(cx);
    let underline_state = state.clone();
    let variant_state = state.clone();
    let color_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-link-underline",
            "underline",
            knobs.underline,
            &LINK_UNDERLINES,
            move |underline, _window, cx| {
                set_knobs(&underline_state, cx, |knobs| knobs.underline = underline)
            },
            cx,
        ),
        knob_select(
            "playground-link-variant",
            "variant",
            knobs.variant,
            &TYPOGRAPHY_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
        knob_select(
            "playground-link-color",
            "color",
            knobs.color,
            &PLAYGROUND_COLORS,
            move |color, _window, cx| set_knobs(&color_state, cx, |knobs| knobs.color = color),
            cx,
        ),
        knob_switch(
            "playground-link-disabled",
            "disabled",
            knobs.disabled,
            flag_handler(&state, |knobs| &mut knobs.disabled),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .typography(TypographyLevel::BodyMd)
                        .child("Read the\u{a0}")
                        .child(Link::new(
                            "playground-link-preview",
                            "community guidelines",
                            LinkProps {
                                underline: knobs.underline,
                                variant: knobs.variant,
                                color: knobs.color.into(),
                                ..LinkProps::default()
                            },
                        ))
                        .child("\u{a0}before posting.")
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
                        Link::new(
                            SharedString::from(format!(
                                "playground-link-color-{}",
                                color.knob_name()
                            )),
                            capitalize(color.knob_name()),
                            LinkProps {
                                color: (*color).into(),
                                ..LinkProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Link",
        "Inline navigation inside text. Use Button for actions that don't navigate.",
        demos,
        cx,
    )
}

impl KnobValue for i8 {
    fn knob_name(self) -> &'static str {
        ["0", "1", "2", "3", "4", "5"][self.clamp(0, 5) as usize]
    }
}

const PAPER_ELEVATIONS: [i8; 6] = [0, 1, 2, 3, 4, 5];

#[derive(Debug, Clone, Copy)]
struct PaperKnobs {
    variant: PaperVariant,
    color: Color,
    elevation: i8,
}

fn centered_label(level: TypographyLevel, text: impl Into<SharedString>) -> AnyElement {
    div()
        .typography(level)
        .child(text.into())
        .into_any_element()
}

pub(super) fn paper_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-paper-knobs", cx, |_window, _cx| PaperKnobs {
        variant: PaperVariant::Elevation,
        color: Color::Neutral,
        elevation: 1,
    });
    let knobs = *state.read(cx);
    let variant_state = state.clone();
    let color_state = state.clone();
    let elevation_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-paper-variant",
            "variant",
            knobs.variant,
            &PAPER_VARIANTS,
            move |variant, _window, cx| {
                set_knobs(&variant_state, cx, |knobs| knobs.variant = variant)
            },
            cx,
        ),
        knob_select(
            "playground-paper-color",
            "color",
            knobs.color,
            &PLAYGROUND_COLORS,
            move |color, _window, cx| set_knobs(&color_state, cx, |knobs| knobs.color = color),
            cx,
        ),
        knob_select(
            "playground-paper-elevation",
            "elevation",
            knobs.elevation,
            &PAPER_ELEVATIONS,
            move |elevation, _window, cx| {
                set_knobs(&elevation_state, cx, |knobs| knobs.elevation = elevation)
            },
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let elevation = knobs.elevation;
                vec![
                    paper(
                        PaperProps {
                            variant: knobs.variant,
                            color: knobs.color.into(),
                            elevation,
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .w(px(PAPER_PLAYGROUND_SIZE.0))
                    .h(px(PAPER_PLAYGROUND_SIZE.1))
                    .rounded(px(PAPER_RADIUS))
                    .items_center()
                    .justify_center()
                    .child(centered_label(TypographyLevel::BodySm, "Paper"))
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Elevation").render(
            preview,
            |_window, cx| {
                PAPER_ELEVATIONS
                    .iter()
                    .map(|level| {
                        let elevation = *level;
                        paper(
                            PaperProps {
                                elevation,
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .size(px(PAPER_ELEVATION_SIZE))
                        .rounded(px(PAPER_RADIUS))
                        .items_center()
                        .justify_center()
                        .child(centered_label(TypographyLevel::BodyXs, level.knob_name()))
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("App wrapper")
            .description(
                "@components/Paper picks elevation when you prefer embossed and outlined otherwise, and drops elevation to 0 for soft. Left is the app wrapper, right is raw ui-web, both with no variant.",
            )
            .render(
                preview,
                |_window, cx| {
                    vec![
                        app_paper::paper(
                            PaperProps {
                                elevation: PAPER_WRAPPER_ELEVATION,
                                ..app_paper::default_props()
                            },
                            cx,
                        )
                        .w(px(PAPER_WRAPPER_SIZE.0))
                        .h(px(PAPER_WRAPPER_SIZE.1))
                        .rounded(px(PAPER_RADIUS))
                        .items_center()
                        .justify_center()
                        .child(centered_label(TypographyLevel::BodyXs, "App Paper"))
                        .into_any_element(),
                        paper(
                            PaperProps {
                                elevation: PAPER_WRAPPER_ELEVATION,
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .w(px(PAPER_WRAPPER_SIZE.0))
                        .h(px(PAPER_WRAPPER_SIZE.1))
                        .rounded(px(PAPER_RADIUS))
                        .items_center()
                        .justify_center()
                        .child(centered_label(TypographyLevel::BodyXs, "ui-web Paper"))
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Paper",
        "The surface everything sits on. Elevation lightens or darkens it based on the theme.",
        demos,
        cx,
    )
}
