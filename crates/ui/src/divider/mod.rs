use gpui::{
    App, Bounds, Div, FontWeight, Hsla, SharedString, canvas, div, fill, point, prelude::*, px,
    relative, size,
};
use mutualzz_ui_core::{
    Color, ColorValue, Theme, TypographyColor, TypographyColorValue, TypographyLevel,
    resolve_color, resolve_typography_color,
};

use crate::use_theme::ActiveTheme;

const LINE_THICKNESS: f32 = 1.0;
const LINE_MIN_LENGTH: f32 = 16.0;
const DOUBLE_BORDER_WIDTH: f32 = 3.0;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DividerVariant {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
}

impl DividerVariant {
    pub fn dash_pattern(self) -> Option<(f32, f32)> {
        match self {
            Self::Dashed => Some((4.0, 8.0)),
            Self::Dotted => Some((1.0, 4.0)),
            Self::Solid | Self::Double => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerProps {
    pub orientation: DividerOrientation,
    pub line_color: DividerColor,
    pub inset: DividerInset,
    pub variant: DividerVariant,
}

impl Default for DividerProps {
    fn default() -> Self {
        Self {
            orientation: DividerOrientation::Horizontal,
            line_color: DividerColor::Theme(Color::Neutral),
            inset: DividerInset::None,
            variant: DividerVariant::Solid,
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

fn dashes(orientation: DividerOrientation, color: Hsla, on: f32, period: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            let vertical = orientation == DividerOrientation::Vertical;
            let length = f32::from(if vertical {
                bounds.size.height
            } else {
                bounds.size.width
            });
            let mut start = 0.0;
            while start < length {
                let dash = on.min(length - start);
                let dash_bounds = if vertical {
                    Bounds::new(
                        point(bounds.left(), bounds.top() + px(start)),
                        size(bounds.size.width, px(dash)),
                    )
                } else {
                    Bounds::new(
                        point(bounds.left() + px(start), bounds.top()),
                        size(px(dash), bounds.size.height),
                    )
                };
                window.paint_quad(fill(dash_bounds, color));
                start += period;
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn divider_line(
    orientation: DividerOrientation,
    variant: DividerVariant,
    color: Option<Hsla>,
    grow: bool,
) -> Div {
    let vertical = orientation == DividerOrientation::Vertical;
    let line = div().relative().self_center();
    let line = match (vertical, grow) {
        (true, grow) => line.flex_grow(if grow { 1.0 } else { 0.0 }),
        (false, true) => line
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(relative(0.0)),
        (false, false) => line.flex_none(),
    };
    let line = if vertical {
        line.min_h(px(LINE_MIN_LENGTH))
    } else {
        line.min_w(px(LINE_MIN_LENGTH))
    };
    match variant {
        DividerVariant::Double => {
            let line = if vertical {
                line.w(px(DOUBLE_BORDER_WIDTH + LINE_THICKNESS))
            } else {
                line.h(px(DOUBLE_BORDER_WIDTH))
            };
            match color {
                Some(color) => line.child(double_lines(orientation, color)),
                None => line,
            }
        }
        _ => {
            let line = if vertical {
                line.w(px(LINE_THICKNESS))
            } else {
                line.h(px(LINE_THICKNESS))
            };
            match (variant.dash_pattern(), color) {
                (Some((on, period)), Some(color)) => {
                    line.child(dashes(orientation, color, on, period))
                }
                (None, Some(color)) => line.bg(color),
                (_, None) => line,
            }
        }
    }
}

fn double_lines(orientation: DividerOrientation, color: Hsla) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            let gap = DOUBLE_BORDER_WIDTH - LINE_THICKNESS;
            for offset in [0.0, gap] {
                let line_bounds = if orientation == DividerOrientation::Vertical {
                    Bounds::new(
                        point(bounds.left() + px(offset), bounds.top()),
                        size(px(LINE_THICKNESS), bounds.size.height),
                    )
                } else {
                    Bounds::new(
                        point(bounds.left(), bounds.top() + px(offset)),
                        size(bounds.size.width, px(LINE_THICKNESS)),
                    )
                };
                window.paint_quad(fill(line_bounds, color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub struct DividerText {
    pub text: SharedString,
    pub color: DividerColor,
    pub padding: f32,
    pub level: TypographyLevel,
    pub font_weight: FontWeight,
}

fn render_divider(props: DividerProps, text: Option<DividerText>, cx: &App) -> Div {
    let line_color = resolve_divider_color(props.line_color, cx.theme());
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
    let label = text.map(|text| {
        let text_color = resolve_divider_color(text.color, cx.theme());
        let padding = px(text.padding);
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
        label.child(text.text)
    });
    let show_first_line = props.inset != DividerInset::Start;
    let show_second_line = props.inset != DividerInset::End;
    wrapper
        .when(show_first_line, |wrapper| {
            wrapper.child(divider_line(
                props.orientation,
                props.variant,
                line_color,
                props.inset != DividerInset::HalfStart,
            ))
        })
        .children(label)
        .when(show_second_line, |wrapper| {
            wrapper.child(divider_line(
                props.orientation,
                props.variant,
                line_color,
                props.inset != DividerInset::HalfEnd,
            ))
        })
}

pub fn divider(props: DividerProps, cx: &App) -> Div {
    render_divider(props, None, cx)
}

pub fn divider_with_text(props: DividerProps, text: DividerText, cx: &App) -> Div {
    render_divider(props, Some(text), cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_patterns_match_ui_web_gradients() {
        assert_eq!(DividerVariant::Dashed.dash_pattern(), Some((4.0, 8.0)));
        assert_eq!(DividerVariant::Dotted.dash_pattern(), Some((1.0, 4.0)));
        assert_eq!(DividerVariant::Solid.dash_pattern(), None);
    }
}
