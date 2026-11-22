mod helpers;

pub use helpers::{SliderDimensions, resolve_slider_dimensions};

use helpers::{fraction_for_value, resolve_slider_styles, value_for_fraction};

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, Hsla, MouseButton,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, SharedString, Window, canvas, div,
    point, prelude::*, px, relative,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, resolve_size,
};

use crate::use_theme::ActiveTheme;

const DISABLED_OPACITY: f32 = 0.5;
const THUMB_BORDER_WIDTH: f32 = 2.0;
const LABEL_GAP: f32 = 20.0;
const LABEL_PADDING_Y: f32 = 2.0;
const LABEL_PADDING_X: f32 = 6.0;
const LABEL_RADIUS: f32 = 4.0;
const LABEL_ARROW_WIDTH: f32 = 10.0;
const LABEL_ARROW_HEIGHT: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderValueLabelDisplay {
    #[default]
    Off,
    On,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderOrientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub disabled: bool,
    pub value_label_display: SliderValueLabelDisplay,
    pub orientation: SliderOrientation,
}

impl Default for SliderProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Md),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            disabled: false,
            value_label_display: SliderValueLabelDisplay::Off,
            orientation: SliderOrientation::Horizontal,
        }
    }
}

type ValueHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type ValueFormatter = Rc<dyn Fn(f32) -> SharedString>;

#[derive(Default)]
struct SliderState {
    dragging: bool,
    thumb_hovered: bool,
    track_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    props: SliderProps,
    value: f32,
    on_change: Option<ValueHandler>,
    on_change_committed: Option<ValueHandler>,
    value_label_format: Option<ValueFormatter>,
}

impl Slider {
    pub fn new(id: impl Into<ElementId>, props: SliderProps, value: f32) -> Self {
        Self {
            id: id.into(),
            props,
            value,
            on_change: None,
            on_change_committed: None,
            value_label_format: None,
        }
    }

    pub fn value_label_format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.value_label_format = Some(Rc::new(format));
        self
    }

    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_change_committed(
        mut self,
        handler: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_committed = Some(Rc::new(handler));
        self
    }
}

fn label_arrow(color: Hsla, orientation: SliderOrientation) -> AnyElement {
    let (width, height) = match orientation {
        SliderOrientation::Horizontal => (LABEL_ARROW_WIDTH, LABEL_ARROW_HEIGHT),
        SliderOrientation::Vertical => (LABEL_ARROW_HEIGHT, LABEL_ARROW_WIDTH),
    };
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            let mut builder = PathBuilder::fill();
            builder.move_to(bounds.origin);
            match orientation {
                SliderOrientation::Horizontal => {
                    builder.line_to(point(bounds.right(), bounds.top()));
                    builder.line_to(point(bounds.center().x, bounds.bottom()));
                }
                SliderOrientation::Vertical => {
                    builder.line_to(point(bounds.right(), bounds.center().y));
                    builder.line_to(point(bounds.left(), bounds.bottom()));
                }
            }
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(width))
    .h(px(height))
    .into_any_element()
}

fn value_label(
    text: SharedString,
    fraction: f32,
    props: SliderProps,
    thumb_size: f32,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let font_size = resolve_size(
        props.size,
        TypographyLevel::BodyXs.style().font_size,
        TypographyLevel::BodySm.style().font_size,
        TypographyLevel::BodyMd.style().font_size,
    );
    let background = theme.colors.neutral;
    let bubble = div()
        .text_size(px(font_size))
        .text_color(theme.typography.colors.primary)
        .bg(background)
        .py(px(LABEL_PADDING_Y))
        .px(px(LABEL_PADDING_X))
        .rounded(px(LABEL_RADIUS))
        .whitespace_nowrap()
        .child(text);
    let fraction = fraction.clamp(0.0, 1.0);
    match props.orientation {
        SliderOrientation::Horizontal => div()
            .absolute()
            .left(relative(fraction))
            .top(px(-(thumb_size + LABEL_GAP)))
            .w_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_none()
                    .child(bubble)
                    .child(label_arrow(background, props.orientation)),
            )
            .into_any_element(),
        SliderOrientation::Vertical => div()
            .absolute()
            .bottom(relative(fraction))
            .right(px(thumb_size / 2.0 + LABEL_GAP))
            .h_0()
            .flex()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_none()
                    .child(bubble)
                    .child(label_arrow(background, props.orientation)),
            )
            .into_any_element(),
    }
}

fn value_at(
    position: Point<Pixels>,
    track_bounds: &Rc<Cell<Option<Bounds<Pixels>>>>,
    props: SliderProps,
) -> Option<f32> {
    let bounds = track_bounds.get()?;
    let (offset, length) = match props.orientation {
        SliderOrientation::Horizontal => (position.x - bounds.left(), bounds.size.width),
        SliderOrientation::Vertical => (bounds.bottom() - position.y, bounds.size.height),
    };
    let length = f32::from(length);
    if length <= 0.0 {
        return None;
    }
    let fraction = f32::from(offset) / length;
    Some(value_for_fraction(
        fraction, props.min, props.max, props.step,
    ))
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_window, _cx| SliderState::default());
        let dragging = state.read(cx).dragging;
        let thumb_hovered = state.read(cx).thumb_hovered;
        let track_bounds = state.read(cx).track_bounds.clone();
        let dimensions = resolve_slider_dimensions(props.size);
        let styles = resolve_slider_styles(cx.theme(), props.color, props.variant, thumb_hovered);
        let fraction = fraction_for_value(self.value, props.min, props.max);
        let current_value = self.value;
        let show_label = match props.value_label_display {
            SliderValueLabelDisplay::Off => false,
            SliderValueLabelDisplay::On => true,
            SliderValueLabelDisplay::Auto => dragging || thumb_hovered,
        };
        let label = show_label.then(|| {
            let text = match &self.value_label_format {
                Some(format) => format(current_value),
                None => SharedString::from(format!("{current_value:.0}")),
            };
            value_label(text, fraction, props, dimensions.thumb, cx)
        });

        let track_recorder = {
            let track_bounds = track_bounds.clone();
            let drag_state = state.clone();
            let on_change = self.on_change.clone();
            let on_change_committed = self.on_change_committed.clone();
            canvas(
                move |bounds, _window, _cx| bounds,
                move |bounds, _prepaint, window, _cx| {
                    track_bounds.set(Some(bounds));
                    if !dragging {
                        return;
                    }
                    let move_bounds = track_bounds.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if let (Some(value), Some(on_change)) =
                            (value_at(event.position, &move_bounds, props), &on_change)
                        {
                            on_change(value, window, cx);
                        }
                    });
                    window.on_mouse_event(move |_event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        drag_state.update(cx, |state, cx| {
                            state.dragging = false;
                            cx.notify();
                        });
                        if let Some(on_change_committed) = &on_change_committed {
                            on_change_committed(current_value, window, cx);
                        }
                    });
                },
            )
            .absolute()
            .inset_0()
        };

        let thumb_state = state.clone();
        let hover_state = state.clone();
        let vertical = props.orientation == SliderOrientation::Vertical;
        let thumb_offset = dimensions.track / 2.0 - dimensions.thumb / 2.0;
        let thumb = div()
            .id("slider-thumb")
            .absolute()
            .map(|thumb| {
                if vertical {
                    thumb
                        .top(relative(1.0 - fraction))
                        .left(px(thumb_offset))
                        .mt(px(-dimensions.thumb / 2.0))
                } else {
                    thumb
                        .left(relative(fraction))
                        .top(px(thumb_offset))
                        .ml(px(-dimensions.thumb / 2.0))
                }
            })
            .size(px(dimensions.thumb))
            .rounded_full()
            .bg(styles.thumb_background)
            .when_some(styles.thumb_border, |thumb, border_color| {
                thumb
                    .border(px(THUMB_BORDER_WIDTH))
                    .border_color(border_color)
            })
            .on_hover(move |hovered, _window, cx| {
                let hovered = *hovered;
                hover_state.update(cx, |state, cx| {
                    state.thumb_hovered = hovered;
                    cx.notify();
                });
            })
            .when(!props.disabled, |thumb| {
                thumb.on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
                    cx.stop_propagation();
                    thumb_state.update(cx, |state, cx| {
                        state.dragging = true;
                        cx.notify();
                    });
                })
            });

        let press_state = state.clone();
        let press_bounds = track_bounds.clone();
        let press_change = self.on_change.clone();
        div()
            .id(self.id)
            .relative()
            .map(|root| {
                if vertical {
                    root.flex()
                        .flex_col()
                        .h_full()
                        .py(px(dimensions.thumb / 2.0))
                } else {
                    root.w_full().px(px(dimensions.thumb / 2.0))
                }
            })
            .map(|root| {
                if props.disabled {
                    root.opacity(DISABLED_OPACITY)
                        .cursor(CursorStyle::OperationNotAllowed)
                } else {
                    root.cursor_pointer().on_mouse_down(
                        MouseButton::Left,
                        move |event, window, cx| {
                            if let (Some(value), Some(on_change)) = (
                                value_at(event.position, &press_bounds, props),
                                &press_change,
                            ) {
                                on_change(value, window, cx);
                            }
                            press_state.update(cx, |state, cx| {
                                state.dragging = true;
                                cx.notify();
                            });
                        },
                    )
                }
            })
            .child(
                div()
                    .relative()
                    .map(|track| {
                        if vertical {
                            track.flex_grow(1.0).h_full().w(px(dimensions.track))
                        } else {
                            track.w_full().h(px(dimensions.track))
                        }
                    })
                    .rounded_full()
                    .child(track_recorder)
                    .child(
                        div()
                            .absolute()
                            .map(|empty| {
                                if vertical {
                                    empty.left_0().right_0().top_0().bottom(relative(fraction))
                                } else {
                                    empty.top_0().bottom_0().left(relative(fraction)).right_0()
                                }
                            })
                            .rounded_full()
                            .bg(styles.empty_track),
                    )
                    .child(
                        div()
                            .absolute()
                            .map(|filled| {
                                if vertical {
                                    filled.left_0().right_0().bottom_0().h(relative(fraction))
                                } else {
                                    filled.top_0().bottom_0().left_0().w(relative(fraction))
                                }
                            })
                            .rounded_full()
                            .when_some(styles.filled_track, |filled, background| {
                                filled.bg(background)
                            })
                            .when_some(styles.filled_border, |filled, border_color| {
                                filled.border_1().border_color(border_color)
                            }),
                    )
                    .child(thumb)
                    .children(label),
            )
    }
}
