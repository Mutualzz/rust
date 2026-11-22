use gpui::{App, DefiniteLength, Window, div, prelude::*, px, relative};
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
}

impl LinearProgress {
    pub fn determinate(props: LinearProgressProps) -> Self {
        Self { props }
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
            .child(
                div()
                    .h_full()
                    .w(relative(props.value.clamp(0.0, 100.0) / 100.0))
                    .bg(base),
            )
    }
}
