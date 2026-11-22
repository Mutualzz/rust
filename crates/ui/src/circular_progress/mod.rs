use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, ElementId, Transformation, Window, div, percentage, prelude::*,
    px, svg,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, Variant, resolve_color, resolve_size, with_alpha,
};

use crate::assets::{CIRCULAR_PROGRESS_ARC, CIRCULAR_PROGRESS_TRACK};
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 32.0;
const MEDIUM_SIZE: f32 = 40.0;
const LARGE_SIZE: f32 = 48.0;
const SPIN_DURATION: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularProgressProps {
    pub size: SizeValue,
    pub variant: Variant,
    pub color: ColorValue,
}

impl Default for CircularProgressProps {
    fn default() -> Self {
        Self {
            size: SizeValue::Size(Size::Md),
            variant: Variant::Soft,
            color: ColorValue::Theme(Color::Primary),
        }
    }
}

#[derive(IntoElement)]
pub struct CircularProgress {
    id: ElementId,
    props: CircularProgressProps,
}

impl CircularProgress {
    pub fn new(id: impl Into<ElementId>, props: CircularProgressProps) -> Self {
        Self {
            id: id.into(),
            props,
        }
    }
}

impl RenderOnce for CircularProgress {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let diameter = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let base = resolve_color(props.color, cx.theme());
        let track = match props.variant {
            Variant::Solid => Some(with_alpha(base, 50)),
            Variant::Soft => Some(with_alpha(base, 10)),
            Variant::Plain | Variant::Outlined => None,
        };
        div()
            .relative()
            .flex()
            .flex_none()
            .size(px(diameter))
            .when_some(track, |spinner, track| {
                spinner.child(
                    svg()
                        .absolute()
                        .size_full()
                        .path(CIRCULAR_PROGRESS_TRACK)
                        .text_color(track),
                )
            })
            .child(
                svg()
                    .absolute()
                    .size_full()
                    .path(CIRCULAR_PROGRESS_ARC)
                    .text_color(base)
                    .with_animation(
                        self.id,
                        Animation::new(SPIN_DURATION).repeat(),
                        |arc, delta| {
                            arc.with_transformation(Transformation::rotate(percentage(delta)))
                        },
                    ),
            )
    }
}
