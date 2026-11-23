use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui::{
    ActiveTheme, DateTimeInputState, Input, InputColor, InputColorProps, InputNumber,
    InputNumberProps, InputProps, InputState, InputType, Select, SelectOption, SelectProps,
    StyledTypography, Textarea, TextareaProps, resolve_input_base_size,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::{StyleState, StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, DemoAlign, KnobValue, PLAYGROUND_SIZES, PLAYGROUND_VARIANTS, PreviewThemeMode,
    StyleChange, StyleValues, docs_page, knob_select, knob_switch, style_knobs,
};

const TYPES_MAX_WIDTH: f32 = 320.0;
const TEXTAREA_MAX_WIDTH: f32 = 420.0;
const TEXTAREA_MIN_ROWS: usize = 3;
const TEXTAREA_MAX_ROWS: usize = 8;
const FRUITS: [&str; 5] = ["Apple", "Banana", "Cherry", "Grape", "Mango"];
const INITIAL_COLOR: &str = "#7c5cff";

fn input_state(
    id: impl Into<gpui::ElementId>,
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    window.use_keyed_state(id, cx, move |_window, cx| {
        InputState::new(cx).with_placeholder(placeholder)
    })
}

fn value_caption(text: String, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .child(text)
        .into_any_element()
}

fn caption_column(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.0))
        .children(children)
        .into_any_element()
}

#[derive(Debug, Clone, Copy)]
struct FieldKnobs {
    style: StyleState,
    disabled: bool,
    error: bool,
    extra: bool,
}

impl StyledKnobs for FieldKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

fn field_knobs(id: &'static str, window: &mut Window, cx: &mut App) -> Entity<FieldKnobs> {
    window.use_keyed_state(id, cx, |_window, _cx| FieldKnobs {
        style: StyleState {
            variant: Variant::Outlined,
            color: Color::Primary,
            size: Size::Md,
        },
        disabled: false,
        error: false,
        extra: false,
    })
}

fn field_knob_elements(
    prefix: &'static str,
    state: &Entity<FieldKnobs>,
    extra_label: Option<&'static str>,
    cx: &App,
) -> Vec<AnyElement> {
    let knobs = *state.read(cx);
    let mut elements = style_knobs(prefix, knobs.style.values(), style_handler(state), cx);
    elements.push(knob_switch(
        format!("{prefix}-disabled"),
        "disabled",
        knobs.disabled,
        flag_handler(state, |knobs| &mut knobs.disabled),
        cx,
    ));
    elements.push(knob_switch(
        format!("{prefix}-error"),
        "error",
        knobs.error,
        flag_handler(state, |knobs| &mut knobs.error),
        cx,
    ));
    if let Some(label) = extra_label {
        elements.push(knob_switch(
            format!("{prefix}-extra"),
            label,
            knobs.extra,
            flag_handler(state, |knobs| &mut knobs.extra),
            cx,
        ));
    }
    elements
}

fn field_props(knobs: FieldKnobs) -> InputProps {
    InputProps {
        variant: knobs.style.variant,
        color: knobs.style.color.into(),
        size: SizeValue::Size(knobs.style.size),
        disabled: knobs.disabled,
        error: knobs.error,
        ..InputProps::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputKind {
    Text,
    Password,
    Number,
    Search,
    Email,
    Date,
    Time,
}

impl InputKind {
    fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Password => "password",
            Self::Number => "number",
            Self::Search => "search",
            Self::Email => "email",
            Self::Date => "date",
            Self::Time => "time",
        }
    }
}

const INPUT_KINDS: [InputKind; 7] = [
    InputKind::Text,
    InputKind::Password,
    InputKind::Number,
    InputKind::Search,
    InputKind::Email,
    InputKind::Date,
    InputKind::Time,
];

fn typed_input(kind: InputKind, window: &mut Window, cx: &mut App) -> AnyElement {
    let id = SharedString::from(format!("playground-input-type-{}", kind.name()));
    let props = InputProps {
        full_width: true,
        ..InputProps::default()
    };
    match kind {
        InputKind::Number => {
            let value =
                window.use_keyed_state(id.clone(), cx, |_window, _cx| SharedString::default());
            let current = value.read(cx).clone();
            InputNumber::new(
                id,
                current,
                InputNumberProps {
                    full_width: true,
                    ..InputNumberProps::default()
                },
            )
            .on_change(move |next, _window, cx| set_knobs(&value, cx, |value| *value = next))
            .into_any_element()
        }
        InputKind::Date | InputKind::Time => {
            let state = window.use_keyed_state(id.clone(), cx, move |_window, cx| {
                let state = DateTimeInputState::new(id.clone(), cx);
                if kind == InputKind::Date {
                    state.with_date_only()
                } else {
                    state.with_time_only()
                }
            });
            Input::date_time(
                SharedString::from(format!("playground-input-type-{}-field", kind.name())),
                &state,
                props,
            )
            .into_any_element()
        }
        _ => {
            let state = window.use_keyed_state(id.clone(), cx, move |_window, cx| {
                let state = InputState::new(cx).with_placeholder(kind.name());
                if kind == InputKind::Password {
                    state.with_type(InputType::Password)
                } else {
                    state
                }
            });
            let input = Input::new(
                SharedString::from(format!("playground-input-type-{}-field", kind.name())),
                &state,
                props,
            );
            if kind == InputKind::Search {
                input.search().into_any_element()
            } else {
                input.into_any_element()
            }
        }
    }
}

pub(super) fn input_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = field_knobs("playground-input-knobs", window, cx);
    let knobs = *state.read(cx);
    let knob_elements =
        field_knob_elements("playground-input", &state, Some("start decorator"), cx);
    let playground_input = input_state("playground-input-state", "Type something…", window, cx);
    let variant_inputs: Vec<(Variant, Entity<InputState>)> = PLAYGROUND_VARIANTS
        .iter()
        .map(|variant| {
            let placeholder: &'static str = match variant {
                Variant::Solid => "Solid",
                Variant::Soft => "Soft",
                Variant::Outlined => "Outlined",
                Variant::Plain => "Plain",
            };
            (
                *variant,
                input_state(
                    SharedString::from(format!("playground-input-variant-{}", variant.knob_name())),
                    placeholder,
                    window,
                    cx,
                ),
            )
        })
        .collect();
    let size_inputs: Vec<(Size, Entity<InputState>)> = PLAYGROUND_SIZES
        .iter()
        .map(|size| {
            let placeholder: &'static str = match size {
                Size::Sm => "Sm",
                Size::Md => "Md",
                Size::Lg => "Lg",
            };
            (
                *size,
                input_state(
                    SharedString::from(format!("playground-input-size-{}", size.knob_name())),
                    placeholder,
                    window,
                    cx,
                ),
            )
        })
        .collect();

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                let input = Input::new(
                    "playground-input-preview",
                    &playground_input,
                    field_props(knobs),
                );
                let input = if knobs.extra {
                    let icon_size =
                        resolve_input_base_size(SizeValue::Size(knobs.style.size), false).font_size;
                    input.start_decorator(Icon::new(IconName::MagnifyingGlass).size(px(icon_size)))
                } else {
                    input
                };
                vec![input.into_any_element()]
            },
            window,
            cx,
        ),
        Demo::new("Variants").render(
            preview,
            move |_window, _cx| {
                variant_inputs
                    .iter()
                    .map(|(variant, input)| {
                        Input::new(
                            SharedString::from(format!(
                                "playground-input-variant-{}-field",
                                variant.knob_name()
                            )),
                            input,
                            InputProps {
                                variant: *variant,
                                ..InputProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Sizes").render(
            preview,
            move |_window, _cx| {
                size_inputs
                    .iter()
                    .map(|(size, input)| {
                        Input::new(
                            SharedString::from(format!(
                                "playground-input-size-{}-field",
                                size.knob_name()
                            )),
                            input,
                            InputProps {
                                size: SizeValue::Size(*size),
                                ..InputProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Types")
            .description("Password and number render their own components with extra controls.")
            .align(DemoAlign::Start)
            .render(
                preview,
                |window, cx| {
                    let inputs: Vec<AnyElement> = INPUT_KINDS
                        .iter()
                        .map(|kind| typed_input(*kind, window, cx))
                        .collect();
                    vec![
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.5))
                            .w_full()
                            .max_w(px(TYPES_MAX_WIDTH))
                            .children(inputs)
                            .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Input",
        "Single-line text field. The type prop switches to the password, number or color input under the hood.",
        demos,
        cx,
    )
}

pub(super) fn textarea_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state =
        window.use_keyed_state("playground-textarea-knobs", cx, |_window, _cx| FieldKnobs {
            style: StyleState {
                variant: Variant::Outlined,
                color: Color::Primary,
                size: Size::Md,
            },
            disabled: false,
            error: false,
            extra: true,
        });
    let knobs = *state.read(cx);
    let knob_elements = field_knob_elements("playground-textarea", &state, Some("resizable"), cx);
    let textarea_state = window.use_keyed_state("playground-textarea-state", cx, |_window, cx| {
        InputState::new(cx)
            .with_multiline(TEXTAREA_MIN_ROWS, Some(TEXTAREA_MAX_ROWS))
            .with_placeholder("Write something long…")
    });

    let demos = vec![Demo::new("Playground").knobs(knob_elements).render(
        preview,
        move |_window, _cx| {
            vec![
                div()
                    .flex()
                    .w_full()
                    .max_w(px(TEXTAREA_MAX_WIDTH))
                    .child(Textarea::new(
                        "playground-textarea-preview",
                        &textarea_state,
                        TextareaProps {
                            variant: knobs.style.variant,
                            color: knobs.style.color.into(),
                            size: SizeValue::Size(knobs.style.size),
                            disabled: knobs.disabled,
                            resizable: knobs.extra,
                            ..TextareaProps::default()
                        },
                    ))
                    .into_any_element(),
            ]
        },
        window,
        cx,
    )];

    docs_page(
        "Textarea",
        "Multi-line text field that grows between minRows and maxRows.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy)]
struct SelectKnobs {
    style: StyleState,
    disabled: bool,
}

impl StyledKnobs for SelectKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

struct SelectValues {
    single: Option<SharedString>,
    multiple: Vec<SharedString>,
}

fn fruit_options() -> Vec<SelectOption> {
    FRUITS
        .iter()
        .map(|fruit| SelectOption {
            value: SharedString::new_static(fruit),
            label: SharedString::new_static(fruit),
            variant: None,
            content: None,
        })
        .collect()
}

pub(super) fn select_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-select-knobs", cx, |_window, _cx| SelectKnobs {
        style: StyleState {
            variant: Variant::Outlined,
            color: Color::Primary,
            size: Size::Md,
        },
        disabled: false,
    });
    let values = window.use_keyed_state("playground-select-values", cx, |_window, _cx| {
        SelectValues {
            single: None,
            multiple: vec![SharedString::new_static("Apple")],
        }
    });
    let knobs = *state.read(cx);
    let single = values.read(cx).single.clone();
    let multiple = values.read(cx).multiple.clone();
    let mut knob_elements = style_knobs(
        "playground-select",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    knob_elements.push(knob_switch(
        "playground-select-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));

    let single_values = values.clone();
    let multiple_values = values.clone();
    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    Select::new(
                        "playground-select-preview",
                        SelectProps {
                            variant: knobs.style.variant,
                            color: knobs.style.color.into(),
                            size: SizeValue::Size(knobs.style.size),
                            disabled: knobs.disabled,
                        },
                        fruit_options(),
                        single,
                    )
                    .placeholder("Choose a fruit")
                    .on_change(move |fruit, _window, cx| {
                        set_knobs(&single_values, cx, |values| values.single = Some(fruit))
                    })
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Multiple").render(
            preview,
            move |_window, cx| {
                let caption = if multiple.is_empty() {
                    "none".to_string()
                } else {
                    multiple
                        .iter()
                        .map(|fruit| fruit.as_ref())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                vec![caption_column(vec![
                    Select::multiple(
                        "playground-select-multiple",
                        SelectProps::default(),
                        fruit_options(),
                        multiple,
                    )
                    .on_change_multiple(move |fruits, _window, cx| {
                        set_knobs(&multiple_values, cx, |values| values.multiple = fruits)
                    })
                    .into_any_element(),
                    value_caption(format!("value: {caption}"), cx),
                ])]
            },
            window,
            cx,
        ),
    ];

    docs_page("Select", "Pick one or more values from a list.", demos, cx)
}

#[derive(Debug, Clone, Copy)]
struct ColorKnobs {
    size: Size,
    alpha: bool,
    gradient: bool,
    random: bool,
    disabled: bool,
}

impl StyledKnobs for ColorKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        if let StyleChange::Size(size) = change {
            self.size = size;
        }
    }
}

pub(super) fn input_color_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let picked = window.use_keyed_state("playground-input-color-value", cx, |_window, _cx| {
        SharedString::new_static(INITIAL_COLOR)
    });
    let state = window.use_keyed_state("playground-input-color-knobs", cx, |_window, _cx| {
        ColorKnobs {
            size: Size::Md,
            alpha: true,
            gradient: false,
            random: true,
            disabled: false,
        }
    });
    let knobs = *state.read(cx);
    let current = picked.read(cx).clone();
    let mut knob_elements = style_knobs(
        "playground-input-color",
        StyleValues {
            size: Some(knobs.size),
            ..StyleValues::default()
        },
        style_handler(&state),
        cx,
    );
    knob_elements.push(knob_switch(
        "playground-input-color-alpha",
        "allowAlpha",
        knobs.alpha,
        flag_handler(&state, |knobs| &mut knobs.alpha),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-color-gradient",
        "allowGradient",
        knobs.gradient,
        flag_handler(&state, |knobs| &mut knobs.gradient),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-color-random",
        "showRandom",
        knobs.random,
        flag_handler(&state, |knobs| &mut knobs.random),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-color-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));

    let demos = vec![Demo::new("Playground").knobs(knob_elements).render(
        preview,
        move |_window, cx| {
            let caption = value_caption(format!("value: {current}"), cx);
            vec![caption_column(vec![
                InputColor::new(
                    "playground-input-color-preview",
                    current,
                    InputColorProps {
                        size: SizeValue::Size(knobs.size),
                        allow_gradient: knobs.gradient,
                        show_random: knobs.random,
                        disabled: knobs.disabled,
                        ..InputColorProps::default()
                    },
                )
                .on_change(move |color, _window, cx| set_knobs(&picked, cx, |value| *value = color))
                .into_any_element(),
                caption,
            ])]
        },
        window,
        cx,
    )];

    docs_page(
        "InputColor",
        "Color field with a picker popup. This is the only public way into ui-web's ColorPicker.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum NumberStep {
    One,
    Half,
    Five,
}

impl NumberStep {
    fn value(self) -> f64 {
        match self {
            Self::One => 1.0,
            Self::Half => 0.5,
            Self::Five => 5.0,
        }
    }
}

impl KnobValue for NumberStep {
    fn knob_name(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::Half => "0.5",
            Self::Five => "5",
        }
    }
}

const NUMBER_STEPS: [NumberStep; 3] = [NumberStep::One, NumberStep::Half, NumberStep::Five];
const NUMBER_MIN: f64 = 0.0;
const NUMBER_MAX: f64 = 10.0;

#[derive(Debug, Clone, Copy)]
struct NumberKnobs {
    style: StyleState,
    step: NumberStep,
    disabled: bool,
    error: bool,
}

impl StyledKnobs for NumberKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

pub(super) fn input_number_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let value = window.use_keyed_state("playground-input-number-value", cx, |_window, _cx| {
        SharedString::new_static("3")
    });
    let state = window.use_keyed_state("playground-input-number-knobs", cx, |_window, _cx| {
        NumberKnobs {
            style: StyleState {
                variant: Variant::Outlined,
                color: Color::Primary,
                size: Size::Md,
            },
            step: NumberStep::One,
            disabled: false,
            error: false,
        }
    });
    let knobs = *state.read(cx);
    let current = value.read(cx).clone();
    let mut knob_elements = style_knobs(
        "playground-input-number",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    let step_state = state.clone();
    knob_elements.push(knob_select(
        "playground-input-number-step",
        "step",
        knobs.step,
        &NUMBER_STEPS,
        move |step, _window, cx| set_knobs(&step_state, cx, |knobs| knobs.step = step),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-number-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-number-error",
        "error",
        knobs.error,
        flag_handler(&state, |knobs| &mut knobs.error),
        cx,
    ));

    let demos = vec![
        Demo::new("Playground")
            .description(
                "min 0, max 10. Type 99 and click away: it should clamp to 10 and the value below should update too.",
            )
            .knobs(knob_elements)
            .render(
                preview,
                move |_window, cx| {
                    let caption = if current.is_empty() {
                        "empty".to_string()
                    } else {
                        current.to_string()
                    };
                    let caption = value_caption(format!("value: {caption}"), cx);
                    vec![caption_column(vec![
                        InputNumber::new(
                            "playground-input-number-preview",
                            current,
                            InputNumberProps {
                                variant: knobs.style.variant,
                                color: knobs.style.color.into(),
                                size: SizeValue::Size(knobs.style.size),
                                disabled: knobs.disabled,
                                error: knobs.error,
                                step: knobs.step.value(),
                                min: NUMBER_MIN,
                                max: NUMBER_MAX,
                                ..InputNumberProps::default()
                            },
                        )
                        .on_change(move |next, _window, cx| {
                            set_knobs(&value, cx, |value| *value = next)
                        })
                        .into_any_element(),
                        caption,
                    ])]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "InputNumber",
        "Number field with increment and decrement buttons, clamped between min and max. Same as Input with type=number.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy)]
struct PasswordKnobs {
    style: StyleState,
    icon_visible: bool,
    disabled: bool,
    error: bool,
}

impl StyledKnobs for PasswordKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

pub(super) fn input_password_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-input-password-knobs", cx, |_window, _cx| {
        PasswordKnobs {
            style: StyleState {
                variant: Variant::Outlined,
                color: Color::Primary,
                size: Size::Md,
            },
            icon_visible: true,
            disabled: false,
            error: false,
        }
    });
    let password = window.use_keyed_state("playground-input-password-state", cx, |window, cx| {
        let mut state = InputState::new(cx)
            .with_type(InputType::Password)
            .with_placeholder("Password");
        state.set_content("hunter2", window, cx);
        state
    });
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-input-password",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    knob_elements.push(knob_switch(
        "playground-input-password-icon",
        "iconVisible",
        knobs.icon_visible,
        flag_handler(&state, |knobs| &mut knobs.icon_visible),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-password-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-input-password-error",
        "error",
        knobs.error,
        flag_handler(&state, |knobs| &mut knobs.error),
        cx,
    ));

    let demos = vec![
        Demo::new("Playground")
            .description(
                "Tab to the eye button and press Enter or Space; it should toggle. When disabled, the field must not be editable.",
            )
            .knobs(knob_elements)
            .render(
                preview,
                move |_window, _cx| {
                    vec![
                        Input::new(
                            "playground-input-password-preview",
                            &password,
                            InputProps {
                                variant: knobs.style.variant,
                                color: knobs.style.color.into(),
                                size: SizeValue::Size(knobs.style.size),
                                icon_visible: knobs.icon_visible,
                                disabled: knobs.disabled,
                                error: knobs.error,
                                ..InputProps::default()
                            },
                        )
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "InputPassword",
        "Password field with a show/hide toggle. Same as Input with type=password.",
        demos,
        cx,
    )
}
