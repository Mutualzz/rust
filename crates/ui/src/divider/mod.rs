use gpui::{App, Div, FontWeight, Hsla, SharedString, div, prelude::*, px, relative};
use mutualzz_ui_core::{
    Color, ColorValue, Theme, TypographyColor, TypographyColorValue, TypographyLevel,
    resolve_color, resolve_typography_color,
};

use crate::use_theme::ActiveTheme;

const LINE_THICKNESS: f32 = 1.0;
const LINE_MIN_LENGTH: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DividerOrientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DividerColor {
    Theme(Color),
    Typography(TypographyColor),
    Custom(Hsla),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DividerInset {
    #[default]
    None,
    HalfStart,
    HalfEnd,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerProps {
    pub orientation: DividerOrientation,
    pub line_color: DividerColor,
    pub inset: DividerInset,
}

impl Default for DividerProps {
    fn default() -> Self {
        Self {
            orientation: DividerOrientation::Horizontal,
            line_color: DividerColor::Theme(Color::Neutral),
            inset: DividerInset::None,
        }
    }
}

fn resolve_divider_color(color: DividerColor, theme: &Theme) -> Option<Hsla> {
    match color {
        DividerColor::Theme(color) => Some(resolve_color(ColorValue::Theme(color), theme)),
        DividerColor::Typography(color) => {
            resolve_typography_color(TypographyColorValue::Theme(color), theme)
        }
        DividerColor::Custom(color) => Some(color),
    }
}

fn divider_line(orientation: DividerOrientation, color: Option<Hsla>) -> Div {
    divider_line_with_grow(orientation, color, true)
}

fn divider_line_with_grow(orientation: DividerOrientation, color: Option<Hsla>, grow: bool) -> Div {
    let line = if grow {
        div().flex_grow(1.0).flex_basis(relative(0.0))
    } else {
        div().flex_none()
    };
    let line = match orientation {
        DividerOrientation::Vertical => line.w(px(LINE_THICKNESS)).min_h(px(LINE_MIN_LENGTH)),
        DividerOrientation::Horizontal => line.h(px(LINE_THICKNESS)).min_w(px(LINE_MIN_LENGTH)),
    };
    match color {
        Some(color) => line.bg(color),
        None => line,
    }
}

pub fn divider(props: DividerProps, cx: &App) -> Div {
    let color = resolve_divider_color(props.line_color, cx.theme());
    let wrapper = div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .self_stretch();
    let wrapper = match props.orientation {
        DividerOrientation::Vertical => wrapper.flex_col().h_full(),
        DividerOrientation::Horizontal => wrapper.flex_row().w_full().min_w_0(),
    };
    wrapper
        .child(divider_line(props.orientation, color))
        .child(divider_line(props.orientation, color))
}

pub struct DividerText {
    pub text: SharedString,
    pub color: DividerColor,
    pub padding: f32,
    pub level: TypographyLevel,
    pub font_weight: FontWeight,
}

pub fn divider_with_text(props: DividerProps, text: DividerText, cx: &App) -> Div {
    let line_color = resolve_divider_color(props.line_color, cx.theme());
    let text_color = resolve_divider_color(text.color, cx.theme());
    let padding = px(text.padding);
    let wrapper = div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .self_stretch();
    let wrapper = match props.orientation {
        DividerOrientation::Vertical => wrapper.flex_col().h_full(),
        DividerOrientation::Horizontal => wrapper.flex_row().w_full().min_w_0(),
    };
    let label = div()
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .line_height(relative(1.0))
        .text_size(px(text.level.style().font_size))
        .font_weight(text.font_weight)
        .when_some(text_color, |label, color| label.text_color(color));
    let label = match props.orientation {
        DividerOrientation::Vertical => label.py(padding),
        DividerOrientation::Horizontal => label.px(padding),
    };
    let show_first_line = props.inset != DividerInset::Start;
    let show_second_line = props.inset != DividerInset::End;
    wrapper
        .when(show_first_line, |wrapper| {
            wrapper.child(divider_line_with_grow(
                props.orientation,
                line_color,
                props.inset != DividerInset::HalfStart,
            ))
        })
        .child(label.child(text.text))
        .when(show_second_line, |wrapper| {
            wrapper.child(divider_line_with_grow(
                props.orientation,
                line_color,
                props.inset != DividerInset::HalfEnd,
            ))
        })
}
