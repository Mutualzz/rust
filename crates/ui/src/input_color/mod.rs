use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, Entity, Pixels, SharedString, Subscription, Window, anchored, deferred,
    div, point, prelude::*, px, svg,
};
use mutualzz_ui_core::{
    Color, ColorValue, Hsva, OverlaySurfaceRole, Size, SizeValue, SurfaceRole,
    TypographyColorValue, Variant, is_light, negate, random_hex_color, resolve_color, resolve_size,
    theme_spacing, with_alpha,
};

use crate::assets::RANDOM_COLOR_ICON;
use crate::button::ButtonColor;
use crate::color_picker::{
    ColorPicker, GradientColorPicker, is_gradient_value, random_linear_gradient,
};
use crate::icon_button::{IconButton, IconButtonProps};
use crate::input::{Input, InputProps};
use crate::input_base::{InputState, InputStateEvent};
use crate::paper::{PaperProps, PaperVariant, paper};
use crate::use_theme::ActiveTheme;

const SWATCH_SMALL: f32 = 16.0;
const SWATCH_MEDIUM: f32 = 20.0;
const SWATCH_LARGE: f32 = 24.0;
const SWATCH_RADIUS_RATIO: f32 = 0.25;
const SWATCH_BORDER: f32 = 2.0;
const RANDOM_ICON_SMALL: f32 = 8.0;
const RANDOM_ICON_MEDIUM: f32 = 12.0;
const RANDOM_ICON_LARGE: f32 = 16.0;
const RANDOM_BUTTON_PADDING: f32 = 2.0;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_PADDING: f32 = 2.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_ELEVATION: i8 = 5;
const POPOVER_PRIORITY: usize = 5;
const PICKER_ESTIMATED_HEIGHT: f32 = 232.0;
const GRADIENT_PICKER_ESTIMATED_HEIGHT: f32 = 420.0;
const MAX_GRADIENT_ANGLE: u32 = 361;
const REOPEN_GUARD: Duration = Duration::from_millis(200);

type ChangeHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputColorProps {
    pub variant: Variant,
    pub size: SizeValue,
    pub full_width: bool,
    pub disabled: bool,
    pub show_random: bool,
    pub allow_gradient: bool,
}

impl Default for InputColorProps {
    fn default() -> Self {
        Self {
            variant: Variant::Outlined,
            size: SizeValue::Size(Size::Md),
            full_width: false,
            disabled: false,
            show_random: false,
            allow_gradient: false,
        }
    }
}

struct InputColorState {
    input: Entity<InputState>,
    synced_value: SharedString,
    invalid: bool,
    was_focused: bool,
    open: bool,
    focused_stop: usize,
    closed_at: Option<Instant>,
    swatch_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: Option<ChangeHandler>,
    _subscription: Subscription,
}

#[derive(IntoElement)]
pub struct InputColor {
    id: ElementId,
    value: SharedString,
    props: InputColorProps,
    on_change: Option<ChangeHandler>,
}

impl InputColor {
    pub fn new(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
        props: InputColorProps,
    ) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            props,
            on_change: None,
        }
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

pub fn is_valid_hex(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.starts_with('#') && Hsva::from_hex(trimmed).is_some()
}

fn gradient_stop_colors(value: &str) -> Vec<Hsva> {
    mutualzz_ui_core::parse_linear_gradient(value)
        .map(|gradient| {
            gradient
                .stops
                .into_iter()
                .map(|stop| Hsva::from_hsla(stop.color))
                .collect()
        })
        .unwrap_or_default()
}

fn display_text(value: &str, allow_gradient: bool, focused_stop: usize) -> SharedString {
    if allow_gradient {
        let stops = gradient_stop_colors(value);
        if let Some(stop) = stops.get(focused_stop).or_else(|| stops.first()) {
            return stop.to_hex().into();
        }
    }
    SharedString::from(value.to_owned())
}

fn gradient_sync_key(value: &str, focused_stop: usize) -> SharedString {
    format!("{value}#{focused_stop}").into()
}

fn random_gradient_angle() -> u32 {
    let digits = random_hex_color();
    let seed = u32::from_str_radix(digits.trim_start_matches('#'), 16).unwrap_or_default();
    seed % MAX_GRADIENT_ANGLE
}

impl RenderOnce for InputColor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = self.value.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let input = cx.new(InputState::new);
            let subscription = cx.subscribe_in(
                &input,
                window,
                |state: &mut InputColorState, input, event: &InputStateEvent, window, cx| {
                    if *event != InputStateEvent::Edited {
                        return;
                    }
                    let text: SharedString = input.read(cx).text().to_owned().into();
                    if is_valid_hex(&text) {
                        state.invalid = false;
                    }
                    if let Some(on_change) = state.on_change.clone() {
                        on_change(text, window, cx);
                    }
                    cx.notify();
                },
            );
            InputColorState {
                input,
                synced_value: SharedString::default(),
                invalid: false,
                was_focused: false,
                open: false,
                focused_stop: 0,
                closed_at: None,
                swatch_bounds: Rc::new(Cell::new(None)),
                on_change: None,
                _subscription: subscription,
            }
        });

        let allow_gradient = self.props.allow_gradient;
        let is_gradient = allow_gradient && is_gradient_value(&value);
        let input = state.read(cx).input.clone();
        let focused = input.read(cx).is_focused(window);
        let on_change = self.on_change.clone();
        let focused_stop = state.read(cx).focused_stop;
        let sync_key: SharedString = if is_gradient {
            gradient_sync_key(&value, focused_stop)
        } else {
            value.clone()
        };
        let needs_sync = state.read(cx).synced_value != sync_key && !focused;
        let blurred = state.read(cx).was_focused && !focused;
        if needs_sync {
            let shown_text = display_text(&value, is_gradient, focused_stop);
            input.update(cx, |input, cx| input.set_content(shown_text, window, cx));
        }
        if blurred {
            let text = input.read(cx).text().trim().to_owned();
            let valid = is_valid_hex(&text) || (allow_gradient && is_gradient_value(&text));
            if let (true, Some(hsva)) = (valid, Hsva::from_hex(&text)) {
                let normalized = hsva.to_hex();
                if normalized != text {
                    input.update(cx, |input, cx| input.set_content(normalized, window, cx));
                }
            }
            state.update(cx, |state, _cx| state.invalid = !valid);
        }
        state.update(cx, |state, _cx| {
            state.on_change = on_change;
            state.was_focused = focused;
            if needs_sync {
                state.synced_value = sync_key.clone();
            }
        });

        let theme = cx.theme();
        let invalid = state.read(cx).invalid;
        let shown = if is_gradient {
            gradient_stop_colors(&value)
                .first()
                .map(|stop| stop.to_hsla())
        } else {
            Hsva::from_hex(&value).map(Hsva::to_hsla)
        }
        .unwrap_or(theme.colors.neutral);
        let text_color = if invalid {
            theme.colors.danger
        } else if is_light(shown) {
            shown
        } else {
            negate(shown)
        };
        let root_color = if invalid {
            resolve_color(ColorValue::Theme(Color::Danger), theme)
        } else {
            shown
        };

        let swatch_size = resolve_size(self.props.size, SWATCH_SMALL, SWATCH_MEDIUM, SWATCH_LARGE);
        let open = state.read(cx).open;
        let swatch_cell = state.read(cx).swatch_bounds.clone();
        let toggle_state = state.clone();
        let swatch = div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                swatch_cell.set(children_bounds.first().copied());
            })
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "swatch")))
                    .flex_none()
                    .size(px(swatch_size))
                    .rounded(px(swatch_size * SWATCH_RADIUS_RATIO))
                    .bg(shown)
                    .border(px(SWATCH_BORDER))
                    .border_color(with_alpha(shown, 60))
                    .cursor_pointer()
                    .hover(move |style| {
                        style
                            .bg(with_alpha(shown, 90))
                            .border_color(with_alpha(shown, 80))
                    })
                    .active(move |style| style.bg(with_alpha(shown, 80)))
                    .on_click(move |_event, _window, cx| {
                        toggle_state.update(cx, |state, cx| {
                            let recently_closed = state
                                .closed_at
                                .is_some_and(|closed_at| closed_at.elapsed() < REOPEN_GUARD);
                            state.open = !state.open && !recently_closed;
                            cx.notify();
                        });
                    }),
            );

        let popover = (open && !invalid)
            .then(|| state.read(cx).swatch_bounds.get())
            .flatten()
            .map(|anchor| {
                let viewport = window.viewport_size();
                let estimated_height = if allow_gradient {
                    GRADIENT_PICKER_ESTIMATED_HEIGHT
                } else {
                    PICKER_ESTIMATED_HEIGHT
                };
                let space_below = f32::from(viewport.height) - f32::from(anchor.bottom());
                let fits_below = space_below >= estimated_height + POPOVER_OFFSET;
                let top = if fits_below {
                    anchor.bottom() + px(POPOVER_OFFSET)
                } else {
                    anchor.top() - px(POPOVER_OFFSET + estimated_height)
                };
                let center_x = anchor.left() + anchor.size.width / 2.0;
                let close_state = state.clone();
                let picker_state = state.clone();
                let picker_change = self.on_change.clone();
                let picker_input = input.clone();
                let hsva = Hsva::from_hex(&value).unwrap_or(Hsva {
                    h: 0.0,
                    s: 0.0,
                    v: 0.0,
                    alpha: 1.0,
                });
                deferred(
                    anchored()
                        .position(point(center_x, top))
                        .anchor(gpui::Anchor::TopCenter)
                        .snap_to_window()
                        .child(
                            paper(
                                PaperProps {
                                    variant: PaperVariant::Elevation,
                                    elevation: POPOVER_ELEVATION,
                                    color: ColorValue::Custom(shown),
                                    surface_role: Some(SurfaceRole::Overlay(
                                        OverlaySurfaceRole::Popover,
                                    )),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .id(ElementId::from((self.id.clone(), "popover")))
                            .p(theme_spacing(POPOVER_PADDING))
                            .rounded(px(POPOVER_RADIUS))
                            .occlude()
                            .on_mouse_down_out(move |_event, _window, cx| {
                                close_state.update(cx, |state, cx| {
                                    if state.open {
                                        state.open = false;
                                        state.closed_at = Some(Instant::now());
                                        cx.notify();
                                    }
                                });
                            })
                            .child(crate::occluder::occluder())
                            .child(if allow_gradient {
                                let stop_state = state.clone();
                                GradientColorPicker::new(
                                    ElementId::from((self.id.clone(), "picker")),
                                    value.clone(),
                                )
                                .allow_gradient(true)
                                .on_stop_change(move |index, _window, cx| {
                                    stop_state.update(cx, |state, cx| {
                                        state.focused_stop = index;
                                        cx.notify();
                                    });
                                })
                                .on_change(move |next, window, cx| {
                                    let next_is_gradient = is_gradient_value(&next);
                                    let focused_stop = picker_state.read(cx).focused_stop;
                                    let shown_text =
                                        display_text(&next, next_is_gradient, focused_stop);
                                    picker_input.update(cx, |input, cx| {
                                        input.set_content(shown_text, window, cx);
                                    });
                                    picker_state.update(cx, |state, _cx| {
                                        state.invalid = false;
                                        state.synced_value = if next_is_gradient {
                                            gradient_sync_key(&next, focused_stop)
                                        } else {
                                            next.clone()
                                        };
                                    });
                                    if let Some(on_change) = &picker_change {
                                        on_change(next, window, cx);
                                    }
                                })
                                .into_any_element()
                            } else {
                                ColorPicker::new(ElementId::from((self.id.clone(), "picker")), hsva)
                                    .on_change(move |next, window, cx| {
                                        let hex: SharedString = next.to_hex().into();
                                        picker_input.update(cx, |input, cx| {
                                            input.set_content(hex.clone(), window, cx);
                                        });
                                        picker_state.update(cx, |state, _cx| {
                                            state.invalid = false;
                                            state.synced_value = hex.clone();
                                        });
                                        if let Some(on_change) = &picker_change {
                                            on_change(hex, window, cx);
                                        }
                                    })
                                    .into_any_element()
                            }),
                        ),
                )
                .with_priority(POPOVER_PRIORITY)
            });

        let random_multi_stop = gradient_stop_colors(&value).len() > 1;
        let random_button = self.props.show_random.then(|| {
            let random_input = input.clone();
            let random_state = state.clone();
            let random_change = self.on_change.clone();
            let icon_size = resolve_size(
                self.props.size,
                RANDOM_ICON_SMALL,
                RANDOM_ICON_MEDIUM,
                RANDOM_ICON_LARGE,
            );
            IconButton::with_content(
                ElementId::from((self.id.clone(), "random")),
                svg()
                    .path(RANDOM_COLOR_ICON)
                    .size(px(icon_size))
                    .text_color(theme.typography.colors.primary),
                IconButtonProps {
                    color: ButtonColor::Custom(root_color),
                    variant: self.props.variant,
                    padding: px(RANDOM_BUTTON_PADDING),
                    ..IconButtonProps::default()
                },
            )
            .on_click(move |_event, window, cx| {
                let next: SharedString = if is_gradient && random_multi_stop {
                    random_linear_gradient(random_gradient_angle()).into()
                } else {
                    random_hex_color().into()
                };
                let next_is_gradient = is_gradient_value(&next);
                let shown_text = display_text(&next, next_is_gradient, 0);
                random_input.update(cx, |input, cx| input.set_content(shown_text, window, cx));
                random_state.update(cx, |state, _cx| {
                    state.invalid = false;
                    state.focused_stop = 0;
                    state.synced_value = if next_is_gradient {
                        gradient_sync_key(&next, 0)
                    } else {
                        next.clone()
                    };
                });
                if let Some(on_change) = &random_change {
                    on_change(next, window, cx);
                }
            })
        });

        div()
            .when(self.props.full_width, |root| root.w_full())
            .child(
                Input::new(
                    ElementId::from((self.id.clone(), "input")),
                    &input,
                    InputProps {
                        color: ColorValue::Custom(root_color),
                        text_color: TypographyColorValue::Custom(text_color),
                        variant: self.props.variant,
                        size: self.props.size,
                        error: invalid,
                        full_width: self.props.full_width,
                        disabled: self.props.disabled,
                        ..InputProps::default()
                    },
                )
                .start_decorator(swatch)
                .when_some(random_button, |input, button| input.end_decorator(button)),
            )
            .children(popover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_hash_prefixed_hex_is_valid() {
        assert!(is_valid_hex("#ed4245"));
        assert!(is_valid_hex(" #abc "));
        assert!(!is_valid_hex("ed4245"));
        assert!(!is_valid_hex("#zzzzzz"));
    }
}
