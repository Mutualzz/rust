use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, KeyDownEvent, SharedString, Subscription, Window, div, prelude::*, px,
    relative, svg,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyColor, TypographyColorValue, Variant,
    resolve_size, theme_spacing,
};

use crate::assets::{NUMBER_DECREMENT_ICON, NUMBER_INCREMENT_ICON};
use crate::input::{Input, InputProps};
use crate::input_base::{InputState, InputStateEvent, InputType};
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 12.0;
const MEDIUM_SIZE: f32 = 14.0;
const LARGE_SIZE: f32 = 16.0;
const SPINNER_HEIGHT_RATIO: f32 = 1.6;
const SPINNER_WIDTH_RATIO: f32 = 1.2;
const SPINNER_RADIUS: f32 = 4.0;
const SPINNER_MARGIN_START: f32 = 1.0;
const SPINNER_ICON_SIZE: f32 = 12.0;

type ChangeHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputNumberProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub full_width: bool,
    pub error: bool,
    pub disabled: bool,
    pub step: f64,
    pub min: f64,
    pub max: f64,
}

impl Default for InputNumberProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            text_color: TypographyColorValue::Theme(TypographyColor::Inherit),
            variant: Variant::Outlined,
            size: SizeValue::Size(Size::Md),
            full_width: false,
            error: false,
            disabled: false,
            step: 1.0,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        }
    }
}

struct InputNumberState {
    input: Entity<InputState>,
    synced_value: SharedString,
    was_focused: bool,
    on_change: Option<ChangeHandler>,
    _subscription: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepDirection {
    Up,
    Down,
}

#[derive(IntoElement)]
pub struct InputNumber {
    id: ElementId,
    value: SharedString,
    props: InputNumberProps,
    on_change: Option<ChangeHandler>,
}

impl InputNumber {
    pub fn new(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
        props: InputNumberProps,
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

pub fn parse_float(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let end = trimmed
        .char_indices()
        .scan(false, |seen_dot, (index, character)| {
            let allowed = character.is_ascii_digit()
                || (index == 0 && (character == '-' || character == '+'))
                || (character == '.' && !std::mem::replace(seen_dot, true));
            allowed.then_some(index + character.len_utf8())
        })
        .last()
        .unwrap_or(0);
    trimmed[..end].parse::<f64>().ok()
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

fn set_value(
    input: &Entity<InputState>,
    state: &Entity<InputNumberState>,
    value: String,
    window: &mut Window,
    cx: &mut App,
) {
    let value: SharedString = value.into();
    input.update(cx, |input, cx| input.set_content(value.clone(), window, cx));
    let on_change = state.update(cx, |state, _cx| {
        state.synced_value = value.clone();
        state.on_change.clone()
    });
    if let Some(on_change) = on_change {
        on_change(value, window, cx);
    }
}

fn step_value(
    input: &Entity<InputState>,
    state: &Entity<InputNumberState>,
    props: InputNumberProps,
    direction: StepDirection,
    window: &mut Window,
    cx: &mut App,
) {
    let current = parse_float(input.read(cx).text()).unwrap_or(0.0);
    let delta = match direction {
        StepDirection::Up => props.step,
        StepDirection::Down => -props.step,
    };
    let next = (current + delta).clamp(props.min, props.max);
    set_value(input, state, format_number(next), window, cx);
}

fn spinner_button(
    id: ElementId,
    icon: &'static str,
    disabled: bool,
    on_press: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let hover_background = cx.theme().colors.surface.solid();
    let icon_color = cx.theme().typography.colors.primary;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(relative(0.5))
        .w_full()
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background))
        .when(!disabled, |button| {
            button.on_click(move |_event, window, cx| on_press(window, cx))
        })
        .child(
            svg()
                .path(icon)
                .size(px(SPINNER_ICON_SIZE))
                .text_color(icon_color),
        )
}

impl RenderOnce for InputNumber {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let value = self.value.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(cx).with_type(InputType::Number));
            let subscription = cx.subscribe_in(
                &input,
                window,
                |state: &mut InputNumberState, input, event: &InputStateEvent, window, cx| {
                    if *event != InputStateEvent::Edited {
                        return;
                    }
                    let text: SharedString = input.read(cx).text().to_owned().into();
                    if let Some(on_change) = state.on_change.clone() {
                        on_change(text, window, cx);
                    }
                    cx.notify();
                },
            );
            InputNumberState {
                input,
                synced_value: SharedString::default(),
                was_focused: false,
                on_change: None,
                _subscription: subscription,
            }
        });

        let input = state.read(cx).input.clone();
        let focused = input.read(cx).is_focused(window);
        let needs_sync = state.read(cx).synced_value != value && !focused;
        let blurred = state.read(cx).was_focused && !focused;
        if needs_sync {
            input.update(cx, |input, cx| input.set_content(value.clone(), window, cx));
        }
        let on_change = self.on_change.clone();
        state.update(cx, |state, _cx| {
            state.on_change = on_change;
            state.was_focused = focused;
            if needs_sync {
                state.synced_value = value.clone();
            }
        });
        if blurred {
            let text = input.read(cx).text().to_owned();
            let incomplete = matches!(text.as_str(), "" | "-" | "." | "-.");
            if let Some(parsed) = parse_float(&text).filter(|_| !incomplete) {
                let clamped = parsed.clamp(props.min, props.max);
                if clamped != parsed {
                    set_value(&input, &state, format_number(clamped), window, cx);
                }
            }
        }

        let resolved_size = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let increment_input = input.clone();
        let increment_state = state.clone();
        let decrement_input = input.clone();
        let decrement_state = state.clone();
        let spinner = div()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .flex_shrink_0()
            .overflow_hidden()
            .h(px(resolved_size * SPINNER_HEIGHT_RATIO))
            .w(px(resolved_size * SPINNER_WIDTH_RATIO))
            .rounded(px(SPINNER_RADIUS))
            .ml(theme_spacing(SPINNER_MARGIN_START))
            .child(spinner_button(
                ElementId::from((self.id.clone(), "increment")),
                NUMBER_INCREMENT_ICON,
                props.disabled,
                move |window, cx| {
                    step_value(
                        &increment_input,
                        &increment_state,
                        props,
                        StepDirection::Up,
                        window,
                        cx,
                    )
                },
                cx,
            ))
            .child(spinner_button(
                ElementId::from((self.id.clone(), "decrement")),
                NUMBER_DECREMENT_ICON,
                props.disabled,
                move |window, cx| {
                    step_value(
                        &decrement_input,
                        &decrement_state,
                        props,
                        StepDirection::Down,
                        window,
                        cx,
                    )
                },
                cx,
            ));

        let key_input = input.clone();
        let key_state = state.clone();
        div()
            .when(props.full_width, |root| root.w_full())
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let direction = match event.keystroke.key.as_str() {
                    "up" => StepDirection::Up,
                    "down" => StepDirection::Down,
                    _ => return,
                };
                cx.stop_propagation();
                step_value(&key_input, &key_state, props, direction, window, cx);
            })
            .child(
                Input::new(
                    ElementId::from((self.id.clone(), "input")),
                    &input,
                    InputProps {
                        color: props.color,
                        text_color: props.text_color,
                        variant: props.variant,
                        size: props.size,
                        full_width: props.full_width,
                        error: props.error,
                        disabled: props.disabled,
                        ..InputProps::default()
                    },
                )
                .end_decorator(spinner),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_float_reads_the_leading_number_like_javascript() {
        assert_eq!(parse_float("6"), Some(6.0));
        assert_eq!(parse_float("6."), Some(6.0));
        assert_eq!(parse_float("-2.5"), Some(-2.5));
        assert_eq!(parse_float("1.2.3"), Some(1.2));
        assert_eq!(parse_float(""), None);
        assert_eq!(parse_float("-"), None);
        assert_eq!(parse_float("."), None);
    }

    #[test]
    fn whole_steps_print_without_a_fraction() {
        assert_eq!(format_number(7.0), "7");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(0.5), "0.5");
    }

    #[test]
    fn typing_follows_the_ui_web_key_filter() {
        use crate::input_base::number_key_allowed;
        assert!(number_key_allowed("12", 2, "3"));
        assert!(!number_key_allowed("12", 2, "e"));
        assert!(number_key_allowed("12", 0, "-"));
        assert!(!number_key_allowed("12", 1, "-"));
        assert!(!number_key_allowed("-12", 0, "-"));
        assert!(number_key_allowed("12", 2, "."));
        assert!(!number_key_allowed("1.2", 3, "."));
    }

    #[test]
    fn pasting_accepts_only_signed_decimals() {
        use crate::input_base::number_paste_allowed;
        assert!(number_paste_allowed("42"));
        assert!(number_paste_allowed("-4.5"));
        assert!(number_paste_allowed(".5"));
        assert!(!number_paste_allowed("4e2"));
        assert!(!number_paste_allowed("-"));
        assert!(!number_paste_allowed(""));
        assert!(!number_paste_allowed("1.2.3"));
    }
}
