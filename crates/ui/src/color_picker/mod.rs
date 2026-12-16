mod color_picker_fields;
mod color_swatch_row;
mod gradient;
mod gradient_stop_bar;
mod pointer;
mod recent;

pub use gradient::{
    first_color_hex, gradient_stop_hexes, is_gradient_value, random_linear_gradient,
};
pub use recent::{add_recent_colors, on_recent_colors_change, recent_colors, set_recent_colors};

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Corners, CursorStyle, DispatchPhase, ElementId, Entity, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Subscription, Window, canvas, div,
    fill, hsla, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui_core::{
    Color, ColorValueFormat, GradientFill, GradientFillStop, Hsva, Size, SizeValue, Variant, hex,
    theme_spacing,
};

use crate::button::{Button, ButtonProps};
use crate::icon_button::{IconButton, IconButtonProps};
use crate::input_base::{InputState, InputStateEvent};
use crate::surface::{SurfaceLayers, surface};
use crate::tooltip::{Tooltip, TooltipProps};
use crate::ui_labels::ui_labels;
use crate::use_theme::ActiveTheme;
use color_picker_fields::{FieldInput, color_picker_fields, gradient_fields, handle_field_edit};
use color_swatch_row::color_swatch_row;
use gradient::{
    GradientStop, MAX_GRADIENT_STOPS, insert_gradient_stop, parse_picker_value,
    remove_gradient_stop, sort_stops_stable, to_linear_gradient,
};
use gradient_stop_bar::{gradient_stop_bar, stop_drag_listeners};
use pointer::pointer;

pub const COLOR_PICKER_WIDTH: f32 = 260.0;
const PICKER_GAP: f32 = 1.5;
const SATURATION_RATIO: f32 = 0.75;
const CORNER_RADIUS: f32 = 8.0;
const HUE_HEIGHT: f32 = 14.0;
const HUE_RADIUS: f32 = 7.0;
const SATURATION_KEY_STEP: f32 = 1.0;
const HUE_KEY_STEP: f32 = 3.6;
const HUE_STOPS: [(&str, f32); 7] = [
    ("#ff0000", 0.0),
    ("#ffff00", 0.17),
    ("#00ff00", 0.33),
    ("#00ffff", 0.5),
    ("#0000ff", 0.67),
    ("#ff00ff", 0.83),
    ("#ff0000", 1.0),
];
const BLACK: Hsva = Hsva {
    h: 0.0,
    s: 0.0,
    v: 0.0,
    alpha: 1.0,
};

type ValueHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type BoundsCell = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickerMode {
    Solid,
    Gradient,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DragTarget {
    Saturation,
    Hue,
}

#[derive(Clone, Copy)]
pub(crate) struct StopPointer {
    pub stop_id: u64,
    pub start_x: Pixels,
    pub dragging: bool,
}

pub(crate) struct PickerState {
    pub mode: PickerMode,
    pub stops: Vec<GradientStop>,
    pub angle: f32,
    pub selected_id: u64,
    next_id: u64,
    last_value: SharedString,
    saved_gradient: Option<Vec<GradientStop>>,
    pub format: ColorValueFormat,
    dragging: Option<DragTarget>,
    saturation_bounds: BoundsCell,
    hue_bounds: BoundsCell,
    pub stop_pointer: Option<StopPointer>,
    pub bar_bounds: BoundsCell,
    pub hex_input: Entity<InputState>,
    pub channel_inputs: [Entity<InputState>; 3],
    pub position_input: Entity<InputState>,
    pub angle_input: Entity<InputState>,
    pub on_change: Option<ValueHandler>,
    _subscriptions: Vec<Subscription>,
}

impl PickerState {
    fn new(
        value: &SharedString,
        allow_gradient: bool,
        window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        let hex_input = cx.new(InputState::new);
        let channel_inputs = [
            cx.new(InputState::new),
            cx.new(InputState::new),
            cx.new(InputState::new),
        ];
        let position_input = cx.new(InputState::new);
        let angle_input = cx.new(InputState::new);
        let watched = [
            (hex_input.clone(), FieldInput::Hex),
            (channel_inputs[0].clone(), FieldInput::Channel(0)),
            (channel_inputs[1].clone(), FieldInput::Channel(1)),
            (channel_inputs[2].clone(), FieldInput::Channel(2)),
            (position_input.clone(), FieldInput::Position),
            (angle_input.clone(), FieldInput::Angle),
        ];
        let subscriptions = watched
            .into_iter()
            .map(|(input, field)| {
                cx.subscribe_in(
                    &input,
                    window,
                    move |state: &mut PickerState, input, event: &InputStateEvent, window, cx| {
                        if *event != InputStateEvent::Edited {
                            return;
                        }
                        let text = input.read(cx).text().trim().to_owned();
                        if !handle_field_edit(state, field, &text) {
                            return;
                        }
                        cx.notify();
                        let emitted = state.commit();
                        if let (Some(value), Some(on_change)) = (emitted, state.on_change.clone()) {
                            on_change(value, window, cx);
                        }
                    },
                )
            })
            .collect();
        let mut state = Self {
            mode: PickerMode::Solid,
            stops: Vec::new(),
            angle: 90.0,
            selected_id: 0,
            next_id: 0,
            last_value: value.clone(),
            saved_gradient: None,
            format: ColorValueFormat::Hex,
            dragging: None,
            saturation_bounds: Rc::new(Cell::new(None)),
            hue_bounds: Rc::new(Cell::new(None)),
            stop_pointer: None,
            bar_bounds: Rc::new(Cell::new(None)),
            hex_input,
            channel_inputs,
            position_input,
            angle_input,
            on_change: None,
            _subscriptions: subscriptions,
        };
        state.load(value, allow_gradient);
        state
    }

    fn allocate_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn load(&mut self, value: &str, allow_gradient: bool) {
        let parsed = parse_picker_value(value);
        let gradient = allow_gradient && is_gradient_value(value) && parsed.colors.len() > 1;
        let existing: Vec<u64> = self.stops.iter().map(|stop| stop.id).collect();
        let mut stops: Vec<GradientStop> = parsed
            .colors
            .into_iter()
            .take(if gradient { MAX_GRADIENT_STOPS } else { 1 })
            .enumerate()
            .map(|(index, (hsva, position))| GradientStop {
                id: existing
                    .get(index)
                    .copied()
                    .unwrap_or_else(|| self.allocate_id()),
                hsva: Hsva { alpha: 1.0, ..hsva },
                position: if gradient { position } else { 0.0 },
            })
            .collect();
        sort_stops_stable(&mut stops);
        if !stops.iter().any(|stop| stop.id == self.selected_id) {
            self.selected_id = stops.first().map(|stop| stop.id).unwrap_or_default();
        }
        self.mode = if gradient {
            PickerMode::Gradient
        } else {
            PickerMode::Solid
        };
        self.angle = parsed.angle;
        self.stops = stops;
    }

    fn sync(&mut self, value: &SharedString, allow_gradient: bool) {
        if &self.last_value == value {
            return;
        }
        self.last_value = value.clone();
        let gradient = allow_gradient && is_gradient_value(value);
        let same_solid = !gradient
            && self.mode == PickerMode::Solid
            && Hsva::from_hex(value)
                .zip(self.stops.first())
                .is_some_and(|(incoming, current)| incoming.to_hex() == current.hsva.to_hex());
        if !same_solid {
            self.load(value, allow_gradient);
        }
    }

    pub fn selected(&self) -> GradientStop {
        self.stops
            .iter()
            .find(|stop| stop.id == self.selected_id)
            .or_else(|| self.stops.first())
            .copied()
            .unwrap_or(GradientStop {
                id: 0,
                hsva: BLACK,
                position: 0.0,
            })
    }

    pub fn is_gradient(&self) -> bool {
        self.mode == PickerMode::Gradient && self.stops.len() > 1
    }

    fn build_value(&self) -> SharedString {
        if self.is_gradient() {
            to_linear_gradient(self.angle, &self.stops).into()
        } else {
            self.stops
                .first()
                .map(|stop| stop.hsva.to_hex())
                .unwrap_or_else(|| BLACK.to_hex())
                .into()
        }
    }

    pub fn commit(&mut self) -> Option<SharedString> {
        let value = self.build_value();
        if value == self.last_value {
            return None;
        }
        self.last_value = value.clone();
        Some(value)
    }

    pub fn set_selected_color(&mut self, hsva: Hsva) {
        let selected_id = self.selected().id;
        if let Some(stop) = self.stops.iter_mut().find(|stop| stop.id == selected_id) {
            stop.hsva = Hsva {
                h: hsva.h,
                s: hsva.s,
                v: hsva.v,
                alpha: 1.0,
            };
        }
    }

    fn switch_mode(&mut self, mode: PickerMode) {
        if mode == self.mode {
            return;
        }
        let selected = self.selected();
        if mode == PickerMode::Solid {
            self.saved_gradient = Some(self.stops.clone());
            self.stops = vec![GradientStop {
                position: 0.0,
                ..selected
            }];
            self.selected_id = selected.id;
            self.mode = PickerMode::Solid;
            return;
        }
        let solid = self.stops.first().copied().unwrap_or(selected);
        if let Some(saved) = self.saved_gradient.clone().filter(|saved| saved.len() > 1) {
            self.stops = saved
                .into_iter()
                .map(|stop| {
                    if stop.id == solid.id {
                        GradientStop {
                            position: stop.position,
                            ..solid
                        }
                    } else {
                        stop
                    }
                })
                .collect();
            self.selected_id = solid.id;
            self.mode = PickerMode::Gradient;
            return;
        }
        let added_id = self.allocate_id();
        let base = [GradientStop {
            position: 0.0,
            ..solid
        }];
        if let Some(stops) = insert_gradient_stop(&base, solid.id, added_id) {
            self.stops = stops;
            self.selected_id = added_id;
            self.mode = PickerMode::Gradient;
        }
    }

    fn add_stop(&mut self) {
        let added_id = self.allocate_id();
        if let Some(stops) = insert_gradient_stop(&self.stops, self.selected().id, added_id) {
            self.stops = stops;
            self.selected_id = added_id;
        }
    }

    fn remove_stop(&mut self) {
        let Some((stops, selected_id)) = remove_gradient_stop(&self.stops, self.selected().id)
        else {
            return;
        };
        self.selected_id = selected_id;
        if stops.len() == 1 {
            self.saved_gradient = None;
            self.mode = PickerMode::Solid;
            self.stops = stops
                .into_iter()
                .map(|stop| GradientStop {
                    position: 0.0,
                    ..stop
                })
                .collect();
            return;
        }
        self.stops = stops;
    }
}

pub(crate) fn apply(
    state: &Entity<PickerState>,
    window: &mut Window,
    cx: &mut App,
    mutate: impl FnOnce(&mut PickerState),
) {
    let (emitted, on_change) = state.update(cx, |state, cx| {
        mutate(state);
        cx.notify();
        (state.commit(), state.on_change.clone())
    });
    if let (Some(value), Some(on_change)) = (emitted, on_change) {
        on_change(value, window, cx);
    }
}

#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    value: SharedString,
    allow_gradient: bool,
    on_change: Option<ValueHandler>,
}

impl ColorPicker {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            allow_gradient: false,
            on_change: None,
        }
    }

    pub fn allow_gradient(mut self, allow_gradient: bool) -> Self {
        self.allow_gradient = allow_gradient;
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn interaction(position: Point<Pixels>, bounds: Bounds<Pixels>) -> (f32, f32) {
    let width = f32::from(bounds.size.width).max(1.0);
    let height = f32::from(bounds.size.height).max(1.0);
    (
        (f32::from(position.x - bounds.left()) / width).clamp(0.0, 1.0),
        (f32::from(position.y - bounds.top()) / height).clamp(0.0, 1.0),
    )
}

fn apply_interaction(target: DragTarget, hsva: Hsva, left: f32, top: f32) -> Hsva {
    match target {
        DragTarget::Saturation => Hsva {
            s: left * 100.0,
            v: (1.0 - top) * 100.0,
            ..hsva
        },
        DragTarget::Hue => Hsva {
            h: (360.0 * left).min(359.9),
            ..hsva
        },
    }
}

fn key_interaction(target: DragTarget, hsva: Hsva, key: &str) -> Option<Hsva> {
    match (target, key) {
        (DragTarget::Saturation, "left") => Some(Hsva {
            s: (hsva.s - SATURATION_KEY_STEP).max(0.0),
            ..hsva
        }),
        (DragTarget::Saturation, "right") => Some(Hsva {
            s: (hsva.s + SATURATION_KEY_STEP).min(100.0),
            ..hsva
        }),
        (DragTarget::Saturation, "up") => Some(Hsva {
            v: (hsva.v + SATURATION_KEY_STEP).min(100.0),
            ..hsva
        }),
        (DragTarget::Saturation, "down") => Some(Hsva {
            v: (hsva.v - SATURATION_KEY_STEP).max(0.0),
            ..hsva
        }),
        (DragTarget::Hue, "left") => Some(Hsva {
            h: (hsva.h - HUE_KEY_STEP).max(0.0),
            ..hsva
        }),
        (DragTarget::Hue, "right") => Some(Hsva {
            h: (hsva.h + HUE_KEY_STEP).min(360.0),
            ..hsva
        }),
        _ => None,
    }
}

fn hue_gradient() -> GradientFill {
    GradientFill {
        angle_degrees: 90.0,
        stops: HUE_STOPS
            .iter()
            .map(|(color, position)| GradientFillStop {
                color: hex(color),
                position: *position,
            })
            .collect(),
    }
}

fn drag_listeners(state: &Entity<PickerState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let dragging = snapshot.dragging;
    let saturation_cell = snapshot.saturation_bounds.clone();
    let hue_cell = snapshot.hue_bounds.clone();
    let move_state = state.clone();
    let release_state = state.clone();
    canvas(
        |_bounds, _window, _cx| {},
        move |_bounds, _prepaint, window, _cx| {
            let Some(target) = dragging else {
                return;
            };
            let cell = match target {
                DragTarget::Saturation => saturation_cell.clone(),
                DragTarget::Hue => hue_cell.clone(),
            };
            let move_state = move_state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let Some(bounds) = cell.get() else {
                    return;
                };
                let (left, top) = interaction(event.position, bounds);
                apply(&move_state, window, cx, |state| {
                    let next = apply_interaction(target, state.selected().hsva, left, top);
                    state.set_selected_color(next);
                });
            });
            let release_state = release_state.clone();
            window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                release_state.update(cx, |state, cx| {
                    state.dragging = None;
                    cx.notify();
                });
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0()
    .into_any_element()
}

fn press_handler(
    state: &Entity<PickerState>,
    target: DragTarget,
    cell: BoundsCell,
) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |event, window, cx| {
        if let Some(bounds) = cell.get() {
            let (left, top) = interaction(event.position, bounds);
            apply(&state, window, cx, |state| {
                let next = apply_interaction(target, state.selected().hsva, left, top);
                state.set_selected_color(next);
            });
        }
        state.update(cx, |state, cx| {
            state.dragging = Some(target);
            cx.notify();
        });
    }
}

fn key_target(
    id: &'static str,
    target: DragTarget,
    state: &Entity<PickerState>,
) -> crate::KeyTarget {
    let state = state.clone();
    crate::KeyTarget::new(id)
        .show_ring(false)
        .on_key(move |event, window, cx| {
            let hsva = state.read(cx).selected().hsva;
            let Some(next) = key_interaction(target, hsva, event.keystroke.key.as_str()) else {
                return;
            };
            cx.stop_propagation();
            apply(&state, window, cx, |state| state.set_selected_color(next));
        })
}

fn saturation_area(id: &ElementId, state: &Entity<PickerState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let hsva = snapshot.selected().hsva;
    let cell = snapshot.saturation_bounds.clone();
    let record = cell.clone();
    let pure_hue = Hsva {
        s: 100.0,
        v: 100.0,
        alpha: 1.0,
        ..hsva
    }
    .to_hsla();
    let corners = Corners::all(px(CORNER_RADIUS));
    div()
        .id(ElementId::from((id.clone(), "saturation")))
        .relative()
        .w_full()
        .h(px(COLOR_PICKER_WIDTH * SATURATION_RATIO))
        .cursor(CursorStyle::Crosshair)
        .on_mouse_down(
            MouseButton::Left,
            press_handler(state, DragTarget::Saturation, cell),
        )
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _prepaint, window, _cx| {
                    record.set(Some(bounds));
                    window.paint_quad(
                        fill(
                            bounds,
                            linear_gradient(
                                90.0,
                                linear_color_stop(hsla(0.0, 0.0, 1.0, 1.0), 0.0),
                                linear_color_stop(pure_hue, 1.0),
                            ),
                        )
                        .corner_radii(corners),
                    );
                    window.paint_quad(
                        fill(
                            bounds,
                            linear_gradient(
                                180.0,
                                linear_color_stop(hsla(0.0, 0.0, 0.0, 0.0), 0.0),
                                linear_color_stop(hsla(0.0, 0.0, 0.0, 1.0), 1.0),
                            ),
                        )
                        .corner_radii(corners),
                    );
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            pointer(hsva.to_hsla())
                .left(relative(hsva.s / 100.0))
                .top(relative(1.0 - hsva.v / 100.0)),
        )
        .child(key_target("saturation-key", DragTarget::Saturation, state))
        .into_any_element()
}

fn hue_bar(id: &ElementId, state: &Entity<PickerState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let hsva = snapshot.selected().hsva;
    let cell = snapshot.hue_bounds.clone();
    let record = cell.clone();
    let pure_hue = Hsva {
        s: 100.0,
        v: 100.0,
        alpha: 1.0,
        ..hsva
    }
    .to_hsla();
    surface(
        div()
            .relative()
            .flex_1()
            .h(px(HUE_HEIGHT))
            .rounded(px(HUE_RADIUS)),
        SurfaceLayers {
            gradient: Some(hue_gradient()),
            ..SurfaceLayers::default()
        },
    )
    .id(ElementId::from((id.clone(), "hue")))
    .cursor(CursorStyle::PointingHand)
    .on_mouse_down(
        MouseButton::Left,
        press_handler(state, DragTarget::Hue, cell),
    )
    .child(
        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _prepaint, _window, _cx| record.set(Some(bounds)),
        )
        .absolute()
        .inset_0(),
    )
    .child(
        pointer(pure_hue)
            .left(relative(hsva.h / 360.0))
            .top(relative(0.5)),
    )
    .child(key_target("hue-key", DragTarget::Hue, state))
    .into_any_element()
}

fn icon_action(
    id: ElementId,
    label: SharedString,
    icon: IconName,
    color: Color,
    disabled: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    Tooltip::new(
        ElementId::from((id.clone(), "tooltip")),
        TooltipProps::new(label),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Soft,
                color: color.into(),
                disabled,
                ..IconButtonProps::default()
            },
        )
        .on_click(move |_event, window, cx| on_click(window, cx)),
    )
    .into_any_element()
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = self.value.clone();
        let allow_gradient = self.allow_gradient;
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "picker-state")),
            cx,
            |window, cx| PickerState::new(&value, allow_gradient, window, cx),
        );
        let on_change = self.on_change.clone();
        state.update(cx, |state, _cx| {
            state.sync(&value, allow_gradient);
            state.on_change = on_change;
        });

        let labels = ui_labels(cx);
        let (mode, stop_count, selected_hex, is_gradient) = {
            let snapshot = state.read(cx);
            (
                snapshot.mode,
                snapshot.stops.len(),
                snapshot.selected().hsva.to_hex(),
                snapshot.is_gradient(),
            )
        };

        let mode_buttons = allow_gradient.then(|| {
            let buttons = [
                (PickerMode::Solid, labels.color_solid.clone(), "solid"),
                (
                    PickerMode::Gradient,
                    labels.color_gradient.clone(),
                    "gradient",
                ),
            ]
            .into_iter()
            .map(|(option, label, key)| {
                let active = mode == option;
                let mode_state = state.clone();
                Button::new(
                    ElementId::from((self.id.clone(), key)),
                    label,
                    ButtonProps {
                        variant: if active {
                            Variant::Solid
                        } else {
                            Variant::Soft
                        },
                        color: if active {
                            Color::Primary
                        } else {
                            Color::Neutral
                        }
                        .into(),
                        size: SizeValue::Size(Size::Sm),
                        expand: true,
                        selected: active,
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, window, cx| {
                    apply(&mode_state, window, cx, |state| state.switch_mode(option));
                })
            });
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.75))
                .children(buttons)
        });

        let stop_row = is_gradient.then(|| {
            let add_state = state.clone();
            let remove_state = state.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(div().flex_1().child(gradient_stop_bar(
                    &self.id,
                    &state,
                    labels.color_stop.clone(),
                    cx,
                )))
                .child(icon_action(
                    ElementId::from((self.id.clone(), "add-stop")),
                    labels.add_color_stop.clone(),
                    IconName::Plus,
                    Color::Primary,
                    stop_count >= MAX_GRADIENT_STOPS,
                    move |window, cx| apply(&add_state, window, cx, PickerState::add_stop),
                ))
                .child(icon_action(
                    ElementId::from((self.id.clone(), "remove-stop")),
                    labels.remove_color_stop.clone(),
                    IconName::X,
                    Color::Danger,
                    false,
                    move |window, cx| apply(&remove_state, window, cx, PickerState::remove_stop),
                ))
        });

        let pick_state = state.clone();
        let on_pick: color_swatch_row::PickHandler = Rc::new(move |hsva, window, cx| {
            apply(&pick_state, window, cx, |state| {
                state.set_selected_color(hsva)
            });
        });
        let theme_colors: Vec<String> = {
            let colors = &cx.theme().colors;
            [
                colors.primary,
                colors.neutral,
                colors.success,
                colors.warning,
                colors.danger,
                colors.info,
            ]
            .into_iter()
            .map(|color| Hsva::from_hsla(color).to_hex())
            .collect()
        };
        let theme_row = color_swatch_row(
            ElementId::from((self.id.clone(), "theme-swatches")),
            labels.theme_colors.clone(),
            theme_colors,
            &selected_hex,
            on_pick.clone(),
            cx,
        );
        let recent_row = color_swatch_row(
            ElementId::from((self.id.clone(), "recent-swatches")),
            labels.recent_colors.clone(),
            recent_colors(cx),
            &selected_hex,
            on_pick,
            cx,
        );

        let fields = color_picker_fields(&self.id, &state, &labels, window, cx);
        let gradient_controls =
            is_gradient.then(|| gradient_fields(&self.id, &state, &labels, window, cx));

        div()
            .relative()
            .flex()
            .flex_col()
            .w(px(COLOR_PICKER_WIDTH))
            .gap(theme_spacing(PICKER_GAP))
            .child(drag_listeners(&state, cx))
            .child(stop_drag_listeners(&state, cx))
            .children(mode_buttons)
            .children(stop_row)
            .child(saturation_area(&self.id, &state, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(pointer::POINTER_SIZE))
                    .child(hue_bar(&self.id, &state, cx)),
            )
            .child(fields)
            .children(gradient_controls)
            .children(theme_row)
            .children(recent_row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_step_like_the_electron_picker() {
        let hsva = Hsva {
            h: 2.0,
            s: 99.5,
            v: 50.0,
            alpha: 1.0,
        };
        let saturation = |key: &str| {
            key_interaction(DragTarget::Saturation, hsva, key).map(|next| (next.s, next.v))
        };
        assert_eq!(saturation("right"), Some((100.0, 50.0)));
        assert_eq!(saturation("up"), Some((99.5, 51.0)));
        assert_eq!(saturation("enter"), None);
        let hue = |key: &str| key_interaction(DragTarget::Hue, hsva, key).map(|next| next.h);
        assert_eq!(hue("left"), Some(0.0));
        assert_eq!(hue("up"), None);
    }

    #[test]
    fn saturation_maps_left_to_s_and_top_to_inverse_v() {
        let base = Hsva {
            h: 120.0,
            s: 0.0,
            v: 0.0,
            alpha: 1.0,
        };
        let picked = apply_interaction(DragTarget::Saturation, base, 0.25, 0.75);
        assert_eq!((picked.h, picked.s, picked.v), (120.0, 25.0, 25.0));
        let hue = apply_interaction(DragTarget::Hue, base, 0.5, 0.0);
        assert_eq!(hue.h, 180.0);
    }
}
