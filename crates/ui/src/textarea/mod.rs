use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, ElementId, Entity, Focusable, Hsla, MouseButton,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Size as GpuiSize, Window, canvas,
    div, point, prelude::*, px, relative, size,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyColor, TypographyColorValue, Variant,
    contrast_color, resolve_color, resolve_size, resolve_typography_color, with_alpha,
};

use crate::input_base::InputState;
use crate::use_theme::ActiveTheme;

const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;
const MIN_HEIGHT_RATIO: f32 = 4.0;
const PADDING_BLOCK_RATIO: f32 = 0.5;
const PADDING_INLINE_RATIO: f32 = 0.75;
const GAP_EM: f32 = 0.375;
const RADIUS: f32 = 8.0;
const LINE_HEIGHT: f32 = 1.5;
const DISABLED_OPACITY: f32 = 0.5;
const GRIP_SIZE: f32 = 10.0;
const GRIP_STROKE: f32 = 1.0;
const GRIP_ALPHA: f32 = 0.6;
const MIN_RESIZE_SIZE: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextareaProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub disabled: bool,
    pub resizable: bool,
    pub min_height: Option<Pixels>,
}

impl Default for TextareaProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            text_color: TypographyColorValue::Theme(TypographyColor::Inherit),
            variant: Variant::Outlined,
            size: SizeValue::Size(Size::Md),
            disabled: false,
            resizable: false,
            min_height: None,
        }
    }
}

#[derive(IntoElement)]
pub struct Textarea {
    id: ElementId,
    state: Entity<InputState>,
    props: TextareaProps,
}

impl Textarea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>, props: TextareaProps) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            props,
        }
    }
}

#[derive(Default)]
struct ResizeState {
    size: Option<GpuiSize<Pixels>>,
    drag: Option<(Point<Pixels>, GpuiSize<Pixels>)>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

pub fn resized_dimensions(
    start: GpuiSize<Pixels>,
    origin: Point<Pixels>,
    position: Point<Pixels>,
) -> GpuiSize<Pixels> {
    size(
        (start.width + (position.x - origin.x)).max(px(MIN_RESIZE_SIZE)),
        (start.height + (position.y - origin.y)).max(px(MIN_RESIZE_SIZE)),
    )
}

fn resize_grip(color: Hsla) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            for inset in [0.0, GRIP_SIZE / 2.0] {
                let mut builder = PathBuilder::stroke(px(GRIP_STROKE));
                builder.move_to(point(bounds.left() + px(inset), bounds.bottom()));
                builder.line_to(point(bounds.right(), bounds.top() + px(inset)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(GRIP_SIZE))
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let resizable = props.resizable && !props.disabled;
        let resize_state = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "resize".into()),
            cx,
            |_window, _cx| ResizeState::default(),
        );
        let resized = resize_state.read(cx).size.filter(|_| props.resizable);
        let dragging = resize_state.read(cx).drag;
        let inner_bounds = resize_state.read(cx).bounds.clone();
        let focus_handle = self.state.focus_handle(cx);
        let focused = focus_handle.contains_focused(window, cx);
        let theme = cx.theme();
        let base = resolve_color(props.color, theme);
        let text_color = resolve_typography_color(props.text_color, theme);
        let font_size = resolve_size(
            props.size,
            SMALL_FONT_SIZE,
            MEDIUM_FONT_SIZE,
            LARGE_FONT_SIZE,
        );
        let grip_color = Hsla {
            a: GRIP_ALPHA,
            ..theme.typography.colors.primary
        };
        let background = theme.colors.background.solid();
        let (fill, border, color) = match props.variant {
            Variant::Solid => (
                Some(if focused { with_alpha(base, 90) } else { base }),
                None,
                Some(contrast_color(theme, base)),
            ),
            Variant::Outlined => (
                Some(if focused {
                    with_alpha(base, 5)
                } else {
                    background
                }),
                Some(if focused { base } else { with_alpha(base, 30) }),
                text_color,
            ),
            Variant::Soft => (
                Some(with_alpha(base, if focused { 15 } else { 10 })),
                None,
                text_color,
            ),
            Variant::Plain => (focused.then(|| with_alpha(base, 5)), None, text_color),
        };
        div()
            .id(self.id)
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .flex()
            .items_start()
            .gap(px(font_size * GAP_EM))
            .rounded(px(RADIUS))
            .min_w_0()
            .w_full()
            .min_h(px(font_size * MIN_HEIGHT_RATIO).max(props.min_height.unwrap_or_default()))
            .text_size(px(font_size))
            .line_height(relative(LINE_HEIGHT))
            .when_some(fill, |root, fill| root.bg(fill))
            .when_some(border, |root, border| root.border_1().border_color(border))
            .when_some(color, |root, color| root.text_color(color))
            .when(props.disabled, |root| {
                root.opacity(DISABLED_OPACITY)
                    .cursor(CursorStyle::OperationNotAllowed)
            })
            .when(!props.disabled, |root| {
                root.on_mouse_down(gpui::MouseButton::Left, move |_event, window, cx| {
                    if !window.default_prevented() {
                        window.focus(&focus_handle, cx);
                        window.prevent_default();
                    }
                })
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .map(|input| match resized {
                        Some(resized) => input
                            .flex_none()
                            .w(resized.width)
                            .h(resized.height)
                            .overflow_hidden(),
                        None => input.flex_1().w_full(),
                    })
                    .min_w_0()
                    .py(px(font_size * PADDING_BLOCK_RATIO))
                    .px(px(font_size * PADDING_INLINE_RATIO))
                    .when(!props.disabled, |input| input.cursor(CursorStyle::IBeam))
                    .child(self.state)
                    .when(resizable, |input| {
                        let recorder_bounds = inner_bounds.clone();
                        let drag_state = resize_state.clone();
                        let start_state = resize_state.clone();
                        let start_bounds = inner_bounds.clone();
                        input
                            .child(
                                canvas(
                                    |_bounds, _window, _cx| {},
                                    move |bounds, (), window, _cx| {
                                        recorder_bounds.set(Some(bounds));
                                        let Some((origin, start)) = dragging else {
                                            return;
                                        };
                                        let move_state = drag_state.clone();
                                        window.on_mouse_event(
                                            move |event: &MouseMoveEvent, phase, _window, cx| {
                                                if phase != DispatchPhase::Bubble {
                                                    return;
                                                }
                                                let next = resized_dimensions(
                                                    start,
                                                    origin,
                                                    event.position,
                                                );
                                                move_state.update(cx, |state, cx| {
                                                    state.size = Some(next);
                                                    cx.notify();
                                                });
                                            },
                                        );
                                        let up_state = drag_state.clone();
                                        window.on_mouse_event(
                                            move |_event: &MouseUpEvent, phase, _window, cx| {
                                                if phase != DispatchPhase::Bubble {
                                                    return;
                                                }
                                                up_state.update(cx, |state, cx| {
                                                    state.drag = None;
                                                    cx.notify();
                                                });
                                            },
                                        );
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(
                                div()
                                    .id("textarea-resize-grip")
                                    .absolute()
                                    .right_0()
                                    .bottom_0()
                                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                        cx.stop_propagation();
                                        window.prevent_text_selection();
                                        let Some(bounds) = start_bounds.get() else {
                                            return;
                                        };
                                        start_state.update(cx, |state, cx| {
                                            state.drag = Some((event.position, bounds.size));
                                            cx.notify();
                                        });
                                    })
                                    .child(resize_grip(grip_color)),
                            )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_follows_the_pointer_but_never_collapses() {
        let start = size(px(200.0), px(80.0));
        let origin = point(px(10.0), px(10.0));
        assert_eq!(
            resized_dimensions(start, origin, point(px(60.0), px(30.0))),
            size(px(250.0), px(100.0))
        );
        assert_eq!(
            resized_dimensions(start, origin, point(px(-500.0), px(-500.0))),
            size(px(MIN_RESIZE_SIZE), px(MIN_RESIZE_SIZE))
        );
    }
}
