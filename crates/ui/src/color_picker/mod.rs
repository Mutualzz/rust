mod gradient;

pub use gradient::{first_color_hex, is_gradient_value, random_linear_gradient};

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, Corners, CursorStyle, DispatchPhase, ElementId, Entity,
    Hsla, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window, canvas,
    div, fill, hsla, linear_color_stop, linear_gradient, point, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui_core::{
    Color, GradientFill, GradientFillStop, Hsva, Size, SizeValue, TypographyLevel, Variant, hex,
    is_light, parse_linear_gradient, theme_spacing,
};

use crate::button::{Button, ButtonProps};
use crate::icon_button::{IconButton, IconButtonProps};
use crate::paper::{PaperProps, paper};
use crate::slider::{Slider, SliderProps};
use crate::surface::{SurfaceLayers, surface};
use crate::typography::StyledTypography;
use crate::use_theme::ActiveTheme;
use gradient::{
    GradientStop, MAX_GRADIENT_STOPS, added_stop_hsva, enforce_min_gap, inserted_stop_position,
    parse_picker_value, snap_position, sort_stops, sort_stops_stable, to_linear_gradient,
};

const PICKER_WIDTH: f32 = 200.0;
const PICKER_GAP: f32 = 2.0;
const CORNER_RADIUS: f32 = 8.0;
const HUE_HEIGHT: f32 = 24.0;
const HUE_ROW_GAP: f32 = 2.5;
const POINTER_SIZE: f32 = 28.0;
const POINTER_BORDER: f32 = 2.0;
const POINTER_OFFSET: f32 = 16.0;
const HUE_POINTER_OFFSET_Y: f32 = 3.0;
const POINTER_SHADOW_ALPHA: f32 = 0.2;
const GRADIENT_BAR_HEIGHT: f32 = 32.0;
const GRADIENT_BAR_RADIUS: f32 = 10.0;
const STOP_SIZE: f32 = 24.0;
const STOP_RADIUS: f32 = 5.0;
const STOP_LABEL_OFFSET: f32 = 32.0;
const GRADIENT_BAR_TOP_SPACING: f32 = 7.0;
const ADD_ROW_SPACING: f32 = 1.5;
const STOP_LABEL_WIDTH: f32 = 124.0;
const STOP_LABEL_PADDING_X: f32 = 2.0;
const STOP_LABEL_PADDING_Y: f32 = 1.0;
const STOP_LABEL_RADIUS: f32 = 4.0;
const DRAG_THRESHOLD: f32 = 3.0;
const SATURATION_KEY_STEP: f32 = 1.0;
const HUE_KEY_STEP: f32 = 3.6;
const ROTATION_MAX: f32 = 360.0;
const ADD_COLOR_LABEL: &str = "Add Color";
const HUE_STOPS: [(&str, f32); 7] = [
    ("#ff0000", 0.0),
    ("#ffff00", 0.17),
    ("#00ff00", 0.33),
    ("#00ffff", 0.5),
    ("#0000ff", 0.67),
    ("#ff00ff", 0.83),
    ("#ff0000", 1.0),
];

type ChangeHandler = Rc<dyn Fn(Hsva, &mut Window, &mut App)>;
type ValueHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type StopHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    Saturation,
    Hue,
}

#[derive(Default)]
struct PickerState {
    dragging: Option<DragTarget>,
    saturation_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    hue_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    hsva: Hsva,
    on_change: Option<ChangeHandler>,
}

impl ColorPicker {
    pub fn new(id: impl Into<ElementId>, hsva: Hsva) -> Self {
        Self {
            id: id.into(),
            hsva,
            on_change: None,
        }
    }

    pub fn on_change(mut self, handler: impl Fn(Hsva, &mut Window, &mut App) + 'static) -> Self {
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
            h: 360.0 * left,
            ..hsva
        },
    }
}

fn pointer(color: Hsla) -> gpui::Div {
    div()
        .absolute()
        .size(px(POINTER_SIZE))
        .rounded_full()
        .bg(hsla(0.0, 0.0, 1.0, 1.0))
        .border(px(POINTER_BORDER))
        .border_color(hsla(0.0, 0.0, 1.0, 1.0))
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, POINTER_SHADOW_ALPHA),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(4.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .child(div().size_full().rounded_full().bg(color))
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

struct HsvaControls {
    listeners: AnyElement,
    saturation: AnyElement,
    hue_row: AnyElement,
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

fn key_target(
    id: &'static str,
    target: DragTarget,
    hsva: Hsva,
    on_change: Option<ChangeHandler>,
) -> crate::KeyTarget {
    crate::KeyTarget::new(id)
        .show_ring(false)
        .on_key(move |event, window, cx| {
            let Some(next) = key_interaction(target, hsva, event.keystroke.key.as_str()) else {
                return;
            };
            cx.stop_propagation();
            if let Some(on_change) = &on_change {
                on_change(next, window, cx);
            }
        })
}

fn hsva_controls(
    id: &ElementId,
    hsva: Hsva,
    on_change: Option<ChangeHandler>,
    hue_trailing: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> HsvaControls {
    let state = window.use_keyed_state(id.clone(), cx, |_window, _cx| PickerState::default());
    let dragging = state.read(cx).dragging;
    let saturation_bounds = state.read(cx).saturation_bounds.clone();
    let hue_bounds = state.read(cx).hue_bounds.clone();
    let pure_hue = Hsva {
        s: 100.0,
        v: 100.0,
        alpha: 1.0,
        ..hsva
    }
    .to_hsla();

    let listeners = {
        let on_change = on_change.clone();
        let drag_state = state.clone();
        let saturation_cell = saturation_bounds.clone();
        let hue_cell = hue_bounds.clone();
        canvas(
            |_bounds, _window, _cx| {},
            move |_bounds, _state, window, _cx| {
                let Some(target) = dragging else {
                    return;
                };
                let cell = match target {
                    DragTarget::Saturation => saturation_cell.clone(),
                    DragTarget::Hue => hue_cell.clone(),
                };
                let move_change = on_change.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let (Some(bounds), Some(on_change)) = (cell.get(), &move_change) else {
                        return;
                    };
                    let (left, top) = interaction(event.position, bounds);
                    on_change(apply_interaction(target, hsva, left, top), window, cx);
                });
                let release_state = drag_state.clone();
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
        .size_0()
        .into_any_element()
    };

    let press = |target: DragTarget, cell: Rc<Cell<Option<Bounds<Pixels>>>>| {
        let on_change = on_change.clone();
        let press_state = state.clone();
        move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
            if let (Some(bounds), Some(on_change)) = (cell.get(), &on_change) {
                let (left, top) = interaction(event.position, bounds);
                on_change(apply_interaction(target, hsva, left, top), window, cx);
            }
            press_state.update(cx, |state, cx| {
                state.dragging = Some(target);
                cx.notify();
            });
        }
    };

    let saturation_record = saturation_bounds.clone();
    let saturation = div()
        .id(ElementId::from((id.clone(), "saturation")))
        .relative()
        .w_full()
        .h(px(PICKER_WIDTH))
        .cursor(CursorStyle::Crosshair)
        .on_mouse_down(
            MouseButton::Left,
            press(DragTarget::Saturation, saturation_bounds.clone()),
        )
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _state, window, _cx| {
                    saturation_record.set(Some(bounds));
                    let corners = Corners {
                        top_left: px(CORNER_RADIUS),
                        top_right: px(CORNER_RADIUS),
                        bottom_left: px(0.0),
                        bottom_right: px(0.0),
                    };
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
                .top(relative(1.0 - hsva.v / 100.0))
                .ml(px(-POINTER_OFFSET))
                .mt(px(-POINTER_OFFSET)),
        )
        .child(key_target(
            "saturation-key",
            DragTarget::Saturation,
            hsva,
            on_change.clone(),
        ))
        .into_any_element();

    let hue_record = hue_bounds.clone();
    let hue = surface(
        div()
            .relative()
            .flex_1()
            .h(px(HUE_HEIGHT))
            .rounded_b(px(CORNER_RADIUS)),
        SurfaceLayers {
            gradient: Some(hue_gradient()),
            ..SurfaceLayers::default()
        },
    )
    .id(ElementId::from((id.clone(), "hue")))
    .on_mouse_down(
        MouseButton::Left,
        press(DragTarget::Hue, hue_bounds.clone()),
    )
    .child(
        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _state, _window, _cx| hue_record.set(Some(bounds)),
        )
        .absolute()
        .inset_0(),
    )
    .child(
        pointer(pure_hue)
            .left(relative(hsva.h / 360.0))
            .top_0()
            .ml(px(-POINTER_OFFSET))
            .mt(px(-HUE_POINTER_OFFSET_Y)),
    )
    .child(key_target(
        "hue-key",
        DragTarget::Hue,
        hsva,
        on_change.clone(),
    ));

    let hue_row = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(theme_spacing(HUE_ROW_GAP))
        .child(hue)
        .children(hue_trailing)
        .into_any_element();

    HsvaControls {
        listeners,
        saturation,
        hue_row,
    }
}

fn remembered_or_incoming(remembered: Hsva, incoming: Hsva) -> Hsva {
    if remembered.to_hex() == incoming.to_hex() && remembered.alpha == incoming.alpha {
        remembered
    } else {
        incoming
    }
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let incoming = self.hsva;
        let memory = window.use_keyed_state(
            ElementId::from((self.id.clone(), "color-memory")),
            cx,
            |_window, _cx| incoming,
        );
        let shown = remembered_or_incoming(*memory.read(cx), incoming);
        memory.update(cx, |remembered, _cx| *remembered = shown);
        let on_change = self.on_change.map(|handler| {
            let memory = memory.clone();
            Rc::new(move |next: Hsva, window: &mut Window, cx: &mut App| {
                memory.update(cx, |remembered, _cx| *remembered = next);
                handler(next, window, cx);
            }) as ChangeHandler
        });
        let controls = hsva_controls(&self.id, shown, on_change, None, window, cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .w(px(PICKER_WIDTH))
            .gap(theme_spacing(PICKER_GAP))
            .child(controls.listeners)
            .child(controls.saturation)
            .child(controls.hue_row)
    }
}

#[derive(Clone, Copy)]
struct StopPointer {
    stop_id: u64,
    start_x: Pixels,
    dragging: bool,
}

struct GradientPickerState {
    stops: Vec<GradientStop>,
    selected_id: Option<u64>,
    rotation: f32,
    last_synced: SharedString,
    next_id: u64,
    pointer: Option<StopPointer>,
    hovered_id: Option<u64>,
    bar_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl GradientPickerState {
    fn new(value: &SharedString) -> Self {
        let parsed = parse_picker_value(value);
        let mut state = Self {
            stops: Vec::new(),
            selected_id: None,
            rotation: parsed.angle,
            last_synced: value.clone(),
            next_id: 0,
            pointer: None,
            hovered_id: None,
            bar_bounds: Rc::new(Cell::new(None)),
        };
        state.stops = parsed
            .colors
            .into_iter()
            .map(|(hsva, position)| GradientStop {
                id: state.allocate_id(),
                hsva,
                position,
            })
            .collect();
        state.selected_id = state.stops.first().map(|stop| stop.id);
        state
    }

    fn allocate_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn sync(&mut self, value: &SharedString, allow_gradient: bool) {
        if &self.last_synced == value {
            return;
        }
        let parsed = parse_picker_value(value);
        if is_gradient_value(value) {
            self.rotation = parsed.angle;
        }
        self.last_synced = value.clone();
        if allow_gradient && self.stops.len() > 1 {
            return;
        }
        let same_single_color = !is_gradient_value(value)
            && self.stops.len() == 1
            && parsed.colors.first().zip(self.stops.first()).is_some_and(
                |((incoming, _position), current)| incoming.to_hex() == current.hsva.to_hex(),
            );
        if same_single_color {
            return;
        }
        let existing_ids: Vec<u64> = self.stops.iter().map(|stop| stop.id).collect();
        let mut stops: Vec<GradientStop> = parsed
            .colors
            .into_iter()
            .enumerate()
            .map(|(index, (hsva, position))| GradientStop {
                id: existing_ids
                    .get(index)
                    .copied()
                    .unwrap_or_else(|| self.allocate_id()),
                hsva,
                position,
            })
            .collect();
        sort_stops(&mut stops);
        if !self
            .selected_id
            .is_some_and(|selected| stops.iter().any(|stop| stop.id == selected))
        {
            self.selected_id = stops.first().map(|stop| stop.id);
        }
        self.stops = stops;
    }

    fn current_index(&self) -> usize {
        self.selected_id
            .and_then(|selected| self.stops.iter().position(|stop| stop.id == selected))
            .unwrap_or(0)
    }
}

#[derive(IntoElement)]
pub struct GradientColorPicker {
    id: ElementId,
    value: SharedString,
    allow_gradient: bool,
    on_change: Option<ValueHandler>,
    on_stop_change: Option<StopHandler>,
}

impl GradientColorPicker {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            allow_gradient: false,
            on_change: None,
            on_stop_change: None,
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

    pub fn on_stop_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_stop_change = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone)]
struct Emitter {
    allow_gradient: bool,
    on_change: Option<ValueHandler>,
    on_stop_change: Option<StopHandler>,
}

impl Emitter {
    fn emit(
        &self,
        stops: &[GradientStop],
        index: usize,
        rotation: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(on_change) = &self.on_change else {
            return;
        };
        if self.allow_gradient && stops.len() > 1 {
            on_change(to_linear_gradient(rotation, stops).into(), window, cx);
            return;
        }
        if let Some(stop) = stops.get(index).or_else(|| stops.first()) {
            on_change(stop.hsva.to_hex().into(), window, cx);
        }
    }

    fn stop_changed(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(on_stop_change) = &self.on_stop_change {
            on_stop_change(index, window, cx);
        }
    }
}

fn stop_border(hsva: Hsva, cx: &App) -> Hsla {
    let common = cx.theme().colors.common;
    if is_light(hsva.to_hsla()) {
        common.black
    } else {
        common.white
    }
}

fn gradient_bar(
    id: &ElementId,
    state: &Entity<GradientPickerState>,
    emitter: &Emitter,
    cx: &mut App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let stops = snapshot.stops.clone();
    let rotation = snapshot.rotation;
    let current = snapshot.current_index();
    let hovered_id = snapshot.hovered_id;
    let dragging_id = snapshot
        .pointer
        .filter(|pointer| pointer.dragging)
        .map(|pointer| pointer.stop_id);
    let bar_cell = snapshot.bar_bounds.clone();
    let fill_layers = if stops.len() > 1 {
        SurfaceLayers {
            gradient: parse_linear_gradient(&to_linear_gradient(rotation, &stops)),
            ..SurfaceLayers::default()
        }
    } else {
        SurfaceLayers::default()
    };
    let mut ordered = stops.clone();
    sort_stops(&mut ordered);
    let edge_fill = (ordered.len() > 1).then(|| {
        let first = ordered
            .first()
            .map(|stop| stop.hsva.to_hsla())
            .unwrap_or_default();
        let last = ordered
            .last()
            .map(|stop| stop.hsva.to_hsla())
            .unwrap_or_default();
        linear_gradient(
            90.0,
            linear_color_stop(first, 0.5),
            linear_color_stop(last, 0.5),
        )
    });
    let solid = stops
        .get(current)
        .map(|stop| stop.hsva.to_hsla())
        .unwrap_or_default();
    let handles: Vec<AnyElement> = if stops.len() > 1 {
        stops
            .iter()
            .enumerate()
            .map(|(index, stop)| {
                let stop_id = stop.id;
                let show_label = hovered_id == Some(stop_id) || current == index;
                let press_state = state.clone();
                let hover_state = state.clone();
                let press_emitter = emitter.clone();
                let label = show_label.then(|| {
                    div()
                        .absolute()
                        .top(px(-STOP_LABEL_OFFSET))
                        .left(px((STOP_SIZE - STOP_LABEL_WIDTH) / 2.0))
                        .w(px(STOP_LABEL_WIDTH))
                        .flex()
                        .justify_center()
                        .child(
                            paper(PaperProps::default(), cx)
                                .px(theme_spacing(STOP_LABEL_PADDING_X))
                                .py(theme_spacing(STOP_LABEL_PADDING_Y))
                                .rounded(px(STOP_LABEL_RADIUS))
                                .whitespace_nowrap()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .child(format!("{}%", stop.position.round())),
                                ),
                        )
                });
                div()
                    .id(ElementId::from((
                        id.clone(),
                        SharedString::from(format!("stop-{stop_id}")),
                    )))
                    .absolute()
                    .left(relative(stop.position as f32 / 100.0))
                    .top(relative(0.5))
                    .ml(px(-STOP_SIZE / 2.0))
                    .mt(px(-STOP_SIZE / 2.0))
                    .size(px(STOP_SIZE))
                    .rounded(px(STOP_RADIUS))
                    .border_1()
                    .border_color(stop_border(stop.hsva, cx))
                    .bg(stop.hsva.to_hsla())
                    .cursor(if dragging_id == Some(stop_id) {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_hover(move |hovered, _window, cx| {
                        let hovered = *hovered;
                        hover_state.update(cx, |state, cx| {
                            if hovered {
                                state.hovered_id = Some(stop_id);
                            } else if state.hovered_id == Some(stop_id) {
                                state.hovered_id = None;
                            }
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        cx.stop_propagation();
                        let index = press_state.update(cx, |state, cx| {
                            state.selected_id = Some(stop_id);
                            state.pointer = Some(StopPointer {
                                stop_id,
                                start_x: event.position.x,
                                dragging: false,
                            });
                            cx.notify();
                            state.current_index()
                        });
                        press_emitter.stop_changed(index, window, cx);
                    })
                    .child(
                        crate::KeyTarget::new("stop-key")
                            .radius(px(STOP_RADIUS))
                            .on_key(|_event, _window, _cx| {}),
                    )
                    .children(label)
                    .into_any_element()
            })
            .collect()
    } else {
        Vec::new()
    };
    let track = surface(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(STOP_SIZE / 2.0))
            .right(px(STOP_SIZE / 2.0)),
        fill_layers,
    )
    .child(
        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _state, _window, _cx| bar_cell.set(Some(bounds)),
        )
        .absolute()
        .inset_0(),
    )
    .children(handles);
    div()
        .id(ElementId::from((id.clone(), "gradient-bar")))
        .relative()
        .w_full()
        .h(px(GRADIENT_BAR_HEIGHT))
        .rounded(px(GRADIENT_BAR_RADIUS))
        .when(stops.len() > 1, |bar| {
            bar.mt(theme_spacing(GRADIENT_BAR_TOP_SPACING))
        })
        .when_some(edge_fill, |bar, edge_fill| bar.bg(edge_fill))
        .when(stops.len() <= 1, |bar| bar.bg(solid))
        .child(track)
        .into_any_element()
}

fn stop_drag_listeners(
    state: &Entity<GradientPickerState>,
    emitter: &Emitter,
    cx: &App,
) -> AnyElement {
    let active = state.read(cx).pointer.is_some();
    let move_state = state.clone();
    let release_state = state.clone();
    let move_emitter = emitter.clone();
    let release_emitter = emitter.clone();
    canvas(
        |_bounds, _window, _cx| {},
        move |_bounds, _state, window, _cx| {
            if !active {
                return;
            }
            let move_state = move_state.clone();
            let move_emitter = move_emitter.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let emitted = move_state.update(cx, |state, cx| {
                    let pointer = state.pointer.as_mut()?;
                    if !pointer.dragging {
                        if f32::from((event.position.x - pointer.start_x).abs()) < DRAG_THRESHOLD {
                            return None;
                        }
                        pointer.dragging = true;
                    }
                    let stop_id = pointer.stop_id;
                    let bounds = state.bar_bounds.get()?;
                    let width = f64::from(f32::from(bounds.size.width)).max(1.0);
                    let offset = f64::from(f32::from(event.position.x - bounds.left()));
                    let raw = snap_position((offset / width * 100.0).clamp(0.0, 100.0));
                    let next = enforce_min_gap(&state.stops, stop_id, raw);
                    let stop = state.stops.iter_mut().find(|stop| stop.id == stop_id)?;
                    stop.position = next;
                    cx.notify();
                    Some((state.stops.clone(), state.current_index(), state.rotation))
                });
                if let Some((stops, index, rotation)) = emitted {
                    move_emitter.emit(&stops, index, rotation, window, cx);
                }
            });
            let release_state = release_state.clone();
            let release_emitter = release_emitter.clone();
            window.on_mouse_event(move |_event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let finished = release_state.update(cx, |state, cx| {
                    let pointer = state.pointer.take()?;
                    cx.notify();
                    if !pointer.dragging {
                        return None;
                    }
                    sort_stops_stable(&mut state.stops);
                    state.selected_id = Some(pointer.stop_id);
                    Some((state.stops.clone(), state.current_index(), state.rotation))
                });
                if let Some((stops, index, rotation)) = finished {
                    release_emitter.stop_changed(index, window, cx);
                    release_emitter.emit(&stops, index, rotation, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

impl RenderOnce for GradientColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = self.value.clone();
        let allow_gradient = self.allow_gradient;
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "gradient-state")),
            cx,
            |_window, _cx| GradientPickerState::new(&value),
        );
        state.update(cx, |state, _cx| state.sync(&value, allow_gradient));
        let emitter = Emitter {
            allow_gradient,
            on_change: self.on_change.clone(),
            on_stop_change: self.on_stop_change.clone(),
        };
        let (stops, current, rotation) = {
            let snapshot = state.read(cx);
            (
                snapshot.stops.clone(),
                snapshot.current_index(),
                snapshot.rotation,
            )
        };
        let hsva = stops.get(current).map(|stop| stop.hsva).unwrap_or(Hsva {
            h: 0.0,
            s: 0.0,
            v: 0.0,
            alpha: 1.0,
        });

        let change_state = state.clone();
        let change_emitter = emitter.clone();
        let on_hsva: ChangeHandler = Rc::new(move |next, window, cx| {
            let updated = change_state.update(cx, |state, cx| {
                let index = state.current_index();
                let stop = state.stops.get_mut(index)?;
                stop.hsva = next;
                cx.notify();
                Some((state.stops.clone(), index, state.rotation))
            });
            if let Some((stops, index, rotation)) = updated {
                change_emitter.emit(&stops, index, rotation, window, cx);
            }
        });

        let remove_button = (allow_gradient && stops.len() > 1).then(|| {
            let remove_state = state.clone();
            let remove_emitter = emitter.clone();
            IconButton::new(
                ElementId::from((self.id.clone(), "remove-stop")),
                Icon::new(IconName::X),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: Color::Danger.into(),
                    ..IconButtonProps::default()
                },
            )
            .on_click(move |_event, window, cx| {
                let removed = remove_state.update(cx, |state, cx| {
                    if state.stops.len() <= 1 {
                        return None;
                    }
                    let current = state.current_index();
                    state.stops.remove(current);
                    sort_stops(&mut state.stops);
                    cx.notify();
                    Some((
                        state.stops.clone(),
                        current.min(state.stops.len() - 1),
                        state.rotation,
                    ))
                });
                if let Some((stops, index, rotation)) = removed {
                    remove_emitter.emit(&stops, index, rotation, window, cx);
                }
            })
            .into_any_element()
        });

        let controls = hsva_controls(
            &ElementId::from((self.id.clone(), "controls")),
            hsva,
            Some(on_hsva),
            None,
            window,
            cx,
        );

        let gradient_bar = allow_gradient.then(|| gradient_bar(&self.id, &state, &emitter, cx));
        let drag_listeners = stop_drag_listeners(&state, &emitter, cx);

        let add_button = allow_gradient.then(|| {
            let add_state = state.clone();
            let add_emitter = emitter.clone();
            Button::new(
                ElementId::from((self.id.clone(), "add-stop")),
                ADD_COLOR_LABEL,
                ButtonProps {
                    color: Color::Primary.into(),
                    variant: Variant::Soft,
                    size: SizeValue::Size(Size::Sm),
                    expand: true,
                    disabled: stops.len() >= MAX_GRADIENT_STOPS,
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
            .on_click(move |_event, window, cx| {
                let added = add_state.update(cx, |state, cx| {
                    if state.stops.len() >= MAX_GRADIENT_STOPS {
                        return None;
                    }
                    let current = state.current_index();
                    let base = state.stops.get(current).map(|stop| stop.hsva)?;
                    let anchor = state
                        .selected_id
                        .or_else(|| state.stops.get(current).map(|stop| stop.id))
                        .unwrap_or_default();
                    let added_id = state.allocate_id();
                    let position = inserted_stop_position(&state.stops, anchor);
                    state.stops.push(GradientStop {
                        id: added_id,
                        hsva: added_stop_hsva(base),
                        position,
                    });
                    let adjusted = enforce_min_gap(&state.stops, added_id, position);
                    if let Some(stop) = state.stops.iter_mut().find(|stop| stop.id == added_id) {
                        stop.position = adjusted;
                    }
                    sort_stops(&mut state.stops);
                    state.selected_id = Some(added_id);
                    cx.notify();
                    Some((state.stops.clone(), state.current_index(), state.rotation))
                });
                if let Some((stops, index, rotation)) = added {
                    add_emitter.stop_changed(index, window, cx);
                    add_emitter.emit(&stops, index, rotation, window, cx);
                }
            })
        });

        let rotation_controls = (allow_gradient && stops.len() > 1).then(|| {
            let rotation_state = state.clone();
            let rotation_emitter = emitter.clone();
            let secondary = cx.theme().typography.colors.secondary;
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(theme_spacing(2.0))
                .mt(theme_spacing(2.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(secondary)
                        .child(format!("Rotation: {}°", rotation.round() as i64)),
                )
                .child(
                    Slider::new(
                        ElementId::from((self.id.clone(), "rotation")),
                        SliderProps {
                            min: 0.0,
                            max: ROTATION_MAX,
                            step: 1.0,
                            ..SliderProps::default()
                        },
                        rotation,
                    )
                    .on_change(move |next, window, cx| {
                        let stops = rotation_state.update(cx, |state, cx| {
                            state.rotation = next;
                            cx.notify();
                            state.stops.clone()
                        });
                        if stops.len() > 1 {
                            rotation_emitter.emit(&stops, 0, next, window, cx);
                        }
                    }),
                )
        });

        div()
            .relative()
            .flex()
            .flex_col()
            .w(px(PICKER_WIDTH))
            .gap(theme_spacing(PICKER_GAP))
            .child(controls.listeners)
            .child(drag_listeners)
            .children(gradient_bar)
            .child(controls.saturation)
            .child(controls.hue_row)
            .children(add_button.map(|add_button| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(ADD_ROW_SPACING))
                    .child(add_button)
                    .children(remove_button)
            }))
            .children(rotation_controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_color_keeps_hue_and_saturation_for_the_same_hex() {
        let remembered = Hsva {
            h: 210.0,
            s: 80.0,
            v: 0.4,
            alpha: 1.0,
        };
        let incoming = Hsva::from_hex(&remembered.to_hex()).expect("hex");
        assert_eq!(remembered_or_incoming(remembered, incoming), remembered);
        let other = Hsva::from_hex("#ff0000").expect("hex");
        assert_eq!(remembered_or_incoming(remembered, other), other);
    }

    #[test]
    fn gradient_state_ignores_the_echo_of_its_own_single_color() {
        let mut state = GradientPickerState::new(&SharedString::from("#336699"));
        state.stops[0].hsva = Hsva {
            h: 210.0,
            s: 80.0,
            v: 0.4,
            alpha: 1.0,
        };
        let echo: SharedString = state.stops[0].hsva.to_hex().into();
        state.sync(&echo, true);
        assert_eq!(state.stops[0].hsva.h, 210.0);
        state.sync(&SharedString::from("#ff0000"), true);
        assert_eq!(state.stops[0].hsva.to_hex(), "#ff0000");
    }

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

    #[test]
    fn gradient_state_keeps_its_stops_while_it_has_more_than_one() {
        let gradient: SharedString = "linear-gradient(45deg, #000000 0.0%, #ffffff 100.0%)".into();
        let mut state = GradientPickerState::new(&gradient);
        assert_eq!(state.stops.len(), 2);
        assert_eq!(state.rotation, 45.0);
        state.sync(&"#ff0000".into(), true);
        assert_eq!(state.stops.len(), 2);
        state.sync(&"#00ff00".into(), false);
        assert_eq!(state.stops.len(), 1);
        assert_eq!(state.stops[0].hsva.to_hex(), "#00ff00");
    }
}
