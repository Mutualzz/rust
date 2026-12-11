mod helpers;

pub use helpers::{SliderDimensions, resolve_slider_dimensions};

use helpers::{
    TICK_RATIO, fraction_for_value, mark_values, nearest_thumb, resolve_slider_styles,
    tick_placement, value_for_fraction,
};

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, Hsla, MouseButton,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, SharedString, Window, canvas, div,
    point, prelude::*, px, relative,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, resolve_size, theme_spacing,
};

use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const DISABLED_OPACITY: f32 = 0.5;
const THUMB_BORDER_WIDTH: f32 = 2.0;
const LABEL_GAP: f32 = 20.0;
const LABEL_PADDING_Y: f32 = 0.5;
const LABEL_PADDING_X: f32 = 1.5;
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
    pub marks: bool,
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
            marks: false,
        }
    }
}

type ValueHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type RangeHandler = Rc<dyn Fn([f32; 2], &mut Window, &mut App)>;
type ValueFormatter = Rc<dyn Fn(f32) -> SharedString>;

#[derive(Default)]
struct SliderState {
    dragging: Option<usize>,
    hovered_thumb: Option<usize>,
    track_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

#[derive(Clone)]
enum SliderHandlers {
    Single {
        on_change: Option<ValueHandler>,
        on_change_committed: Option<ValueHandler>,
    },
    Range {
        on_change: Option<RangeHandler>,
        on_change_committed: Option<RangeHandler>,
    },
}

impl SliderHandlers {
    fn change(&self, values: &[f32], window: &mut Window, cx: &mut App) {
        match self {
            Self::Single {
                on_change: Some(handler),
                ..
            } => handler(values[0], window, cx),
            Self::Range {
                on_change: Some(handler),
                ..
            } => handler([values[0], values[1]], window, cx),
            _ => {}
        }
    }

    fn commit(&self, values: &[f32], window: &mut Window, cx: &mut App) {
        match self {
            Self::Single {
                on_change_committed: Some(handler),
                ..
            } => handler(values[0], window, cx),
            Self::Range {
                on_change_committed: Some(handler),
                ..
            } => handler([values[0], values[1]], window, cx),
            _ => {}
        }
    }
}

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    props: SliderProps,
    values: Vec<f32>,
    handlers: SliderHandlers,
    value_label_format: Option<ValueFormatter>,
}

impl Slider {
    pub fn new(id: impl Into<ElementId>, props: SliderProps, value: f32) -> Self {
        Self {
            id: id.into(),
            props,
            values: vec![value],
            handlers: SliderHandlers::Single {
                on_change: None,
                on_change_committed: None,
            },
            value_label_format: None,
        }
    }

    pub fn range(id: impl Into<ElementId>, props: SliderProps, values: [f32; 2]) -> Self {
        Self {
            id: id.into(),
            props,
            values: values.to_vec(),
            handlers: SliderHandlers::Range {
                on_change: None,
                on_change_committed: None,
            },
            value_label_format: None,
        }
    }

    pub fn value_label_format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.value_label_format = Some(Rc::new(format));
        self
    }

    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        if let SliderHandlers::Single { on_change, .. } = &mut self.handlers {
            *on_change = Some(Rc::new(handler));
        }
        self
    }

    pub fn on_change_committed(
        mut self,
        handler: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        if let SliderHandlers::Single {
            on_change_committed,
            ..
        } = &mut self.handlers
        {
            *on_change_committed = Some(Rc::new(handler));
        }
        self
    }

    pub fn on_range_change(
        mut self,
        handler: impl Fn([f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        if let SliderHandlers::Range { on_change, .. } = &mut self.handlers {
            *on_change = Some(Rc::new(handler));
        }
        self
    }

    pub fn on_range_change_committed(
        mut self,
        handler: impl Fn([f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        if let SliderHandlers::Range {
            on_change_committed,
            ..
        } = &mut self.handlers
        {
            *on_change_committed = Some(Rc::new(handler));
        }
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
        .py(theme_spacing(LABEL_PADDING_Y))
        .px(theme_spacing(LABEL_PADDING_X))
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

const FOCUS_RING_GAP: f32 = 2.0;

fn keyboard_value(key: &str, value: f32, props: SliderProps) -> Option<f32> {
    let step = if props.step > 0.0 { props.step } else { 1.0 };
    let large_step = step.max((props.max - props.min) / 10.0);
    let requested = match key {
        "right" | "up" => value + step,
        "left" | "down" => value - step,
        "pageup" => value + large_step,
        "pagedown" => value - large_step,
        "home" => props.min,
        "end" => props.max,
        _ => return None,
    };
    Some(requested.clamp(props.min, props.max))
}

fn with_value(values: &[f32], index: usize, value: f32) -> Vec<f32> {
    let mut next = values.to_vec();
    if let Some(slot) = next.get_mut(index) {
        *slot = value;
    }
    next
}

fn segment(
    start: f32,
    end: f32,
    vertical: bool,
    background: Option<Hsla>,
    border: Option<Hsla>,
) -> AnyElement {
    div()
        .absolute()
        .map(|segment| {
            if vertical {
                segment
                    .left_0()
                    .right_0()
                    .bottom(relative(start))
                    .h(relative((end - start).max(0.0)))
            } else {
                segment
                    .top_0()
                    .bottom_0()
                    .left(relative(start))
                    .w(relative((end - start).max(0.0)))
            }
        })
        .rounded_full()
        .when_some(background, |segment, background| segment.bg(background))
        .when_some(border, |segment, border_color| {
            segment.border_1().border_color(border_color)
        })
        .into_any_element()
}

fn tick(fraction: f32, vertical: bool, track: f32, size: f32, color: Hsla) -> AnyElement {
    let placement = tick_placement(fraction);
    let cross_offset = (track - size) / 2.0;
    div()
        .absolute()
        .map(|tick| {
            if vertical {
                tick.left(px(cross_offset))
                    .bottom(relative(placement.fraction))
                    .mb(px(-size / 2.0))
            } else {
                tick.top(px(cross_offset))
                    .left(relative(placement.fraction))
                    .ml(px(-size * placement.shift))
            }
        })
        .size(px(size))
        .rounded_full()
        .bg(color)
        .into_any_element()
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_window, _cx| SliderState::default());
        let dragging = state.read(cx).dragging;
        let hovered_thumb = state.read(cx).hovered_thumb;
        let track_bounds = state.read(cx).track_bounds.clone();
        let dimensions = resolve_slider_dimensions(props.size);
        let theme = cx.theme();
        let styles = resolve_slider_styles(theme, props.color, props.variant, false);
        let hovered_styles = resolve_slider_styles(theme, props.color, props.variant, true);
        let tick_color = theme.colors.common.white;
        let values: Rc<Vec<f32>> = Rc::new(self.values);
        let fractions: Vec<f32> = values
            .iter()
            .map(|value| fraction_for_value(*value, props.min, props.max))
            .collect();
        let mut sorted_fractions = fractions.clone();
        sorted_fractions.sort_by(|first, second| first.total_cmp(second));
        let is_range = values.len() > 1;
        let vertical = props.orientation == SliderOrientation::Vertical;
        let handlers = self.handlers;
        let focus_targets: Vec<FocusTarget> = if props.disabled {
            Vec::new()
        } else {
            (0..values.len())
                .map(|index| {
                    let id = ElementId::from((self.id.clone(), format!("thumb-{index}")));
                    FocusTarget::new(&id, window, cx)
                })
                .collect()
        };
        let focused_thumb = focus_targets.iter().position(FocusTarget::is_focused);
        let ring_color = cx.theme().typography.colors.primary;

        let labels: Vec<AnyElement> = values
            .iter()
            .enumerate()
            .filter(|(index, _)| match props.value_label_display {
                SliderValueLabelDisplay::Off => false,
                SliderValueLabelDisplay::On => true,
                SliderValueLabelDisplay::Auto => {
                    dragging == Some(*index)
                        || hovered_thumb == Some(*index)
                        || focused_thumb == Some(*index)
                }
            })
            .map(|(index, value)| {
                let text = match &self.value_label_format {
                    Some(format) => format(*value),
                    None => SharedString::from(format!("{value:.0}")),
                };
                value_label(text, fractions[index], props, dimensions.thumb, cx)
            })
            .collect();

        let track_recorder = {
            let track_bounds = track_bounds.clone();
            let drag_state = state.clone();
            let handlers = handlers.clone();
            let values = values.clone();
            canvas(
                move |bounds, _window, _cx| bounds,
                move |bounds, _prepaint, window, _cx| {
                    track_bounds.set(Some(bounds));
                    let Some(index) = dragging else {
                        return;
                    };
                    let move_bounds = track_bounds.clone();
                    let move_handlers = handlers.clone();
                    let move_values = values.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if let Some(value) = value_at(event.position, &move_bounds, props) {
                            move_handlers.change(
                                &with_value(&move_values, index, value),
                                window,
                                cx,
                            );
                        }
                    });
                    let up_handlers = handlers.clone();
                    let up_values = values.clone();
                    window.on_mouse_event(move |_event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        drag_state.update(cx, |state, cx| {
                            state.dragging = None;
                            cx.notify();
                        });
                        up_handlers.commit(&up_values, window, cx);
                    });
                },
            )
            .absolute()
            .inset_0()
        };

        let thumb_offset = dimensions.track / 2.0 - dimensions.thumb / 2.0;
        let mut focus_targets = focus_targets.into_iter();
        let thumbs: Vec<AnyElement> = fractions
            .iter()
            .enumerate()
            .map(|(index, fraction)| {
                let fraction = *fraction;
                let thumb_styles = if hovered_thumb == Some(index) {
                    &hovered_styles
                } else {
                    &styles
                };
                let thumb_state = state.clone();
                let hover_state = state.clone();
                let focus_target = focus_targets.next();
                let ring = focus_target.as_ref().and_then(|target| {
                    target.ring_overlay(ring_color, px(dimensions.thumb / 2.0), FOCUS_RING_GAP)
                });
                let key_handlers = handlers.clone();
                let key_values = values.clone();
                div()
                    .id(("slider-thumb", index))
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
                    .bg(thumb_styles.thumb_background)
                    .when_some(thumb_styles.thumb_border, |thumb, border_color| {
                        thumb
                            .border(px(THUMB_BORDER_WIDTH))
                            .border_color(border_color)
                    })
                    .on_hover(move |hovered, _window, cx| {
                        let hovered = *hovered;
                        hover_state.update(cx, |state, cx| {
                            if hovered {
                                state.hovered_thumb = Some(index);
                            } else if state.hovered_thumb == Some(index) {
                                state.hovered_thumb = None;
                            }
                            cx.notify();
                        });
                    })
                    .children(ring)
                    .children(focus_target.map(|target| {
                        target.key_element(Rc::new(move |event, window, cx| {
                            let Some(value) = keyboard_value(
                                event.keystroke.key.as_str(),
                                key_values[index],
                                props,
                            ) else {
                                return;
                            };
                            cx.stop_propagation();
                            let next = with_value(&key_values, index, value);
                            key_handlers.change(&next, window, cx);
                            key_handlers.commit(&next, window, cx);
                        }))
                    }))
                    .when(!props.disabled, |thumb| {
                        thumb.on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
                            cx.stop_propagation();
                            thumb_state.update(cx, |state, cx| {
                                state.dragging = Some(index);
                                cx.notify();
                            });
                        })
                    })
                    .into_any_element()
            })
            .collect();

        let filled_style = |index: usize| {
            if hovered_thumb == Some(index) {
                (hovered_styles.filled_track, hovered_styles.filled_border)
            } else {
                (styles.filled_track, styles.filled_border)
            }
        };
        let (first_filled, first_border) = filled_style(0);
        let (second_filled, second_border) = filled_style(1);
        let empty_background = Some(styles.empty_track);
        let segments: Vec<AnyElement> = if is_range {
            vec![
                segment(
                    0.0,
                    sorted_fractions[0],
                    vertical,
                    first_filled,
                    first_border,
                ),
                segment(
                    sorted_fractions[0],
                    sorted_fractions[1],
                    vertical,
                    empty_background,
                    None,
                ),
                segment(
                    sorted_fractions[1],
                    1.0,
                    vertical,
                    second_filled,
                    second_border,
                ),
            ]
        } else {
            vec![
                segment(sorted_fractions[0], 1.0, vertical, empty_background, None),
                segment(
                    0.0,
                    sorted_fractions[0],
                    vertical,
                    first_filled,
                    first_border,
                ),
            ]
        };

        let tick_size = (dimensions.thumb * TICK_RATIO).round();
        let ticks: Vec<AnyElement> = if props.marks {
            mark_values(props.min, props.max, props.step)
                .into_iter()
                .map(|mark| {
                    tick(
                        fraction_for_value(mark, props.min, props.max),
                        vertical,
                        dimensions.track,
                        tick_size,
                        tick_color,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };

        let press_state = state.clone();
        let press_bounds = track_bounds.clone();
        let press_handlers = handlers.clone();
        let press_values = values.clone();
        div()
            .id(self.id)
            .user_select_none()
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
                            let Some(value) = value_at(event.position, &press_bounds, props) else {
                                return;
                            };
                            let index = nearest_thumb(&press_values, value);
                            press_handlers.change(
                                &with_value(&press_values, index, value),
                                window,
                                cx,
                            );
                            press_state.update(cx, |state, cx| {
                                state.dragging = Some(index);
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
                    .children(segments)
                    .children(ticks)
                    .children(thumbs)
                    .children(labels),
            )
    }
}
