use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{
    Checkbox, CheckboxGroup, CheckboxGroupProps, CheckboxProps, Radio, RadioProps, Slider,
    SliderOrientation, SliderProps, SliderValueLabelDisplay, Switch, SwitchProps, radio_group,
};
use mutualzz_ui_core::{Color, ColorValue, Orientation, Size, SizeValue, Variant};

use super::{StyleState, StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, KnobValue, ORIENTATIONS, PLAYGROUND_COLORS, PLAYGROUND_SIZES, PLAYGROUND_VARIANTS,
    PreviewThemeMode, StyleChange, capitalize, docs_page, knob_select, knob_switch, style_knobs,
};

const GROUP_OPTIONS: [&str; 3] = ["Email", "Push", "SMS"];
const SLIDER_MAX_WIDTH: f32 = 360.0;
const VERTICAL_SLIDER_HEIGHT: f32 = 160.0;
const MARKS_STEP: f32 = 10.0;

fn toggle_state(
    id: impl Into<gpui::ElementId>,
    initial: bool,
    window: &mut Window,
    cx: &mut App,
) -> Entity<bool> {
    window.use_keyed_state(id, cx, move |_window, _cx| initial)
}

fn set_flag(state: &Entity<bool>, value: bool, cx: &mut App) {
    set_knobs(state, cx, |flag| *flag = value);
}

#[derive(Debug, Clone, Copy)]
struct ToggleKnobs {
    style: StyleState,
    disabled: bool,
    extra: bool,
    orientation: Orientation,
}

impl StyledKnobs for ToggleKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

fn toggle_knobs(id: &'static str, window: &mut Window, cx: &mut App) -> Entity<ToggleKnobs> {
    window.use_keyed_state(id, cx, |_window, _cx| ToggleKnobs {
        style: StyleState {
            variant: Variant::Solid,
            color: Color::Primary,
            size: Size::Md,
        },
        disabled: false,
        extra: false,
        orientation: Orientation::Horizontal,
    })
}

fn disabled_knob(prefix: &'static str, state: &Entity<ToggleKnobs>, cx: &App) -> AnyElement {
    knob_switch(
        format!("{prefix}-disabled"),
        "disabled",
        state.read(cx).disabled,
        flag_handler(state, |knobs| &mut knobs.disabled),
        cx,
    )
}

pub(super) fn checkbox_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = toggle_knobs("playground-checkbox-knobs", window, cx);
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-checkbox",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    knob_elements.push(disabled_knob("playground-checkbox", &state, cx));
    knob_elements.push(knob_switch(
        "playground-checkbox-indeterminate",
        "indeterminate",
        knobs.extra,
        flag_handler(&state, |knobs| &mut knobs.extra),
        cx,
    ));

    let preview_checked = toggle_state("playground-checkbox-preview-checked", true, window, cx);
    let variant_checked: Vec<(Variant, Entity<bool>)> = PLAYGROUND_VARIANTS
        .iter()
        .map(|variant| {
            (
                *variant,
                toggle_state(
                    SharedString::from(format!(
                        "playground-checkbox-variant-{}-checked",
                        variant.knob_name()
                    )),
                    true,
                    window,
                    cx,
                ),
            )
        })
        .collect();
    let color_checked: Vec<(Color, Entity<bool>)> = PLAYGROUND_COLORS
        .iter()
        .map(|color| {
            (
                *color,
                toggle_state(
                    SharedString::from(format!(
                        "playground-checkbox-color-{}-checked",
                        color.knob_name()
                    )),
                    true,
                    window,
                    cx,
                ),
            )
        })
        .collect();
    let group_value = window.use_keyed_state("playground-checkbox-group", cx, |_window, _cx| {
        vec![SharedString::new_static("Email")]
    });

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let checked = *preview_checked.read(cx);
                vec![
                    Checkbox::new(
                        "playground-checkbox-preview",
                        CheckboxProps {
                            variant: knobs.style.variant,
                            color: knobs.style.color.into(),
                            size: SizeValue::Size(knobs.style.size),
                            disabled: knobs.disabled,
                            indeterminate: knobs.extra,
                            checked,
                        },
                    )
                    .label("Remember me")
                    .on_change(move |checked, _window, cx| set_flag(&preview_checked, checked, cx))
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Variants").render(
            preview,
            move |_window, cx| {
                variant_checked
                    .iter()
                    .map(|(variant, checked_state)| {
                        let checked_state = checked_state.clone();
                        Checkbox::new(
                            SharedString::from(format!(
                                "playground-checkbox-variant-{}",
                                variant.knob_name()
                            )),
                            CheckboxProps {
                                variant: *variant,
                                checked: *checked_state.read(cx),
                                ..CheckboxProps::default()
                            },
                        )
                        .label(capitalize(variant.knob_name()))
                        .on_change(move |checked, _window, cx| {
                            set_flag(&checked_state, checked, cx)
                        })
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Colors").render(
            preview,
            move |_window, cx| {
                color_checked
                    .iter()
                    .map(|(color, checked_state)| {
                        let checked_state = checked_state.clone();
                        Checkbox::new(
                            SharedString::from(format!(
                                "playground-checkbox-color-{}",
                                color.knob_name()
                            )),
                            CheckboxProps {
                                color: (*color).into(),
                                checked: *checked_state.read(cx),
                                ..CheckboxProps::default()
                            },
                        )
                        .label(capitalize(color.knob_name()))
                        .on_change(move |checked, _window, cx| {
                            set_flag(&checked_state, checked, cx)
                        })
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Group")
            .description(
                "The group sets color=success and the children set none, so green boxes mean the context reaches them.",
            )
            .render(
                preview,
                move |_window, cx| {
                    let value = group_value.read(cx).clone();
                    let group = GROUP_OPTIONS.iter().fold(
                        CheckboxGroup::new(
                            "playground-checkbox-group",
                            CheckboxGroupProps {
                                orientation: Orientation::Horizontal,
                                color: Some(ColorValue::Theme(Color::Success)),
                                ..CheckboxGroupProps::default()
                            },
                            value,
                        ),
                        |group, option| group.option(*option, *option),
                    );
                    vec![
                        group
                            .on_change(move |values, _window, cx| {
                                set_knobs(&group_value, cx, |value| *value = values)
                            })
                            .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Checkbox",
        "Turns a single option on or off, or picks several options from a group.",
        demos,
        cx,
    )
}

pub(super) fn radio_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = toggle_knobs("playground-radio-knobs", window, cx);
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-radio",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    let orientation_state = state.clone();
    knob_elements.push(knob_select(
        "playground-radio-orientation",
        "orientation",
        knobs.orientation,
        &ORIENTATIONS,
        move |orientation, _window, cx| {
            set_knobs(&orientation_state, cx, |knobs| {
                knobs.orientation = orientation
            })
        },
        cx,
    ));
    knob_elements.push(disabled_knob("playground-radio", &state, cx));
    let picked = window.use_keyed_state("playground-radio-value", cx, |_window, _cx| {
        SharedString::new_static("Email")
    });

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let current = picked.read(cx).clone();
                let radios = GROUP_OPTIONS
                    .iter()
                    .map(|option| {
                        let option: &'static str = option;
                        let picked = picked.clone();
                        Radio::new(
                            SharedString::from(format!("playground-radio-{option}")),
                            RadioProps {
                                variant: knobs.style.variant,
                                color: knobs.style.color.into(),
                                size: SizeValue::Size(knobs.style.size),
                                disabled: knobs.disabled,
                                checked: current.as_ref() == option,
                            },
                        )
                        .label(option)
                        .on_select(move |_window, cx| {
                            set_knobs(&picked, cx, |value| {
                                *value = SharedString::new_static(option)
                            })
                        })
                        .into_any_element()
                    })
                    .collect();
                vec![
                    radio_group(
                        knobs.orientation == Orientation::Horizontal,
                        knobs.disabled,
                        radios,
                    )
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Colors").render(
            preview,
            |_window, _cx| {
                PLAYGROUND_COLORS
                    .iter()
                    .map(|color| {
                        Radio::new(
                            SharedString::from(format!(
                                "playground-radio-color-{}",
                                color.knob_name()
                            )),
                            RadioProps {
                                color: (*color).into(),
                                checked: true,
                                ..RadioProps::default()
                            },
                        )
                        .label(capitalize(color.knob_name()))
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Radio",
        "Picks exactly one option from a group. Use RadioGroup so the radios share a name and value.",
        demos,
        cx,
    )
}

pub(super) fn switch_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = toggle_knobs("playground-switch-knobs", window, cx);
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-switch",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    knob_elements.push(disabled_knob("playground-switch", &state, cx));
    let preview_checked = toggle_state("playground-switch-preview-checked", true, window, cx);
    let color_checked: Vec<(Color, Entity<bool>)> = PLAYGROUND_COLORS
        .iter()
        .map(|color| {
            (
                *color,
                toggle_state(
                    SharedString::from(format!(
                        "playground-switch-color-{}-checked",
                        color.knob_name()
                    )),
                    true,
                    window,
                    cx,
                ),
            )
        })
        .collect();
    let size_checked: Vec<(Size, Entity<bool>)> = PLAYGROUND_SIZES
        .iter()
        .map(|size| {
            (
                *size,
                toggle_state(
                    SharedString::from(format!(
                        "playground-switch-size-{}-checked",
                        size.knob_name()
                    )),
                    true,
                    window,
                    cx,
                ),
            )
        })
        .collect();

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let checked = *preview_checked.read(cx);
                vec![
                    Switch::new(
                        "playground-switch-preview",
                        SwitchProps {
                            variant: knobs.style.variant,
                            color: knobs.style.color.into(),
                            size: SizeValue::Size(knobs.style.size),
                            disabled: knobs.disabled,
                            checked,
                        },
                    )
                    .label("Notifications")
                    .on_change(move |checked, _window, cx| set_flag(&preview_checked, checked, cx))
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Colors").render(
            preview,
            move |_window, cx| {
                color_checked
                    .iter()
                    .map(|(color, checked_state)| {
                        let checked_state = checked_state.clone();
                        Switch::new(
                            SharedString::from(format!(
                                "playground-switch-color-{}",
                                color.knob_name()
                            )),
                            SwitchProps {
                                color: (*color).into(),
                                checked: *checked_state.read(cx),
                                ..SwitchProps::default()
                            },
                        )
                        .on_change(move |checked, _window, cx| {
                            set_flag(&checked_state, checked, cx)
                        })
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Sizes").render(
            preview,
            move |_window, cx| {
                size_checked
                    .iter()
                    .map(|(size, checked_state)| {
                        let checked_state = checked_state.clone();
                        Switch::new(
                            SharedString::from(format!(
                                "playground-switch-size-{}",
                                size.knob_name()
                            )),
                            SwitchProps {
                                size: SizeValue::Size(*size),
                                checked: *checked_state.read(cx),
                                ..SwitchProps::default()
                            },
                        )
                        .on_change(move |checked, _window, cx| {
                            set_flag(&checked_state, checked, cx)
                        })
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Switch",
        "An on/off setting that applies right away, with no save button.",
        demos,
        cx,
    )
}

impl KnobValue for SliderValueLabelDisplay {
    fn knob_name(self) -> &'static str {
        match self {
            SliderValueLabelDisplay::Auto => "auto",
            SliderValueLabelDisplay::On => "on",
            SliderValueLabelDisplay::Off => "off",
        }
    }
}

const VALUE_LABEL_DISPLAYS: [SliderValueLabelDisplay; 3] = [
    SliderValueLabelDisplay::Auto,
    SliderValueLabelDisplay::On,
    SliderValueLabelDisplay::Off,
];

#[derive(Debug, Clone, Copy)]
struct SliderKnobs {
    style: StyleState,
    value_label_display: SliderValueLabelDisplay,
    marks: bool,
    disabled: bool,
}

impl StyledKnobs for SliderKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

struct SliderValues {
    single: f32,
    range: [f32; 2],
    vertical: f32,
}

pub(super) fn slider_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-slider-knobs", cx, |_window, _cx| SliderKnobs {
        style: StyleState {
            variant: Variant::Solid,
            color: Color::Primary,
            size: Size::Md,
        },
        value_label_display: SliderValueLabelDisplay::Auto,
        marks: false,
        disabled: false,
    });
    let values = window.use_keyed_state("playground-slider-values", cx, |_window, _cx| {
        SliderValues {
            single: 40.0,
            range: [20.0, 70.0],
            vertical: 60.0,
        }
    });
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-slider",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    let display_state = state.clone();
    knob_elements.push(knob_select(
        "playground-slider-value-label",
        "valueLabelDisplay",
        knobs.value_label_display,
        &VALUE_LABEL_DISPLAYS,
        move |display, _window, cx| {
            set_knobs(&display_state, cx, |knobs| {
                knobs.value_label_display = display
            })
        },
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-slider-marks",
        "marks",
        knobs.marks,
        flag_handler(&state, |knobs| &mut knobs.marks),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-slider-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));

    let single_values = values.clone();
    let range_values = values.clone();
    let vertical_values = values.clone();
    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, cx| {
                let current = single_values.read(cx).single;
                vec![
                    div()
                        .flex()
                        .w_full()
                        .max_w(px(SLIDER_MAX_WIDTH))
                        .child(
                            Slider::new(
                                "playground-slider-preview",
                                SliderProps {
                                    variant: knobs.style.variant,
                                    color: knobs.style.color.into(),
                                    size: SizeValue::Size(knobs.style.size),
                                    step: if knobs.marks { MARKS_STEP } else { 1.0 },
                                    value_label_display: knobs.value_label_display,
                                    marks: knobs.marks,
                                    disabled: knobs.disabled,
                                    ..SliderProps::default()
                                },
                                current,
                            )
                            .on_change(move |value, _window, cx| {
                                set_knobs(&single_values, cx, |values| values.single = value)
                            }),
                        )
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Range").render(
            preview,
            move |_window, cx| {
                let current = range_values.read(cx).range;
                vec![
                    div()
                        .flex()
                        .w_full()
                        .max_w(px(SLIDER_MAX_WIDTH))
                        .child(
                            Slider::range(
                                "playground-slider-range",
                                SliderProps {
                                    value_label_display: SliderValueLabelDisplay::Auto,
                                    ..SliderProps::default()
                                },
                                current,
                            )
                            .on_range_change(
                                move |range, _window, cx| {
                                    set_knobs(&range_values, cx, |values| values.range = range)
                                },
                            ),
                        )
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Vertical").render(
            preview,
            move |_window, cx| {
                let current = vertical_values.read(cx).vertical;
                vec![
                    div()
                        .flex()
                        .h(px(VERTICAL_SLIDER_HEIGHT))
                        .child(
                            Slider::new(
                                "playground-slider-vertical",
                                SliderProps {
                                    orientation: SliderOrientation::Vertical,
                                    ..SliderProps::default()
                                },
                                current,
                            )
                            .on_change(move |value, _window, cx| {
                                set_knobs(&vertical_values, cx, |values| values.vertical = value)
                            }),
                        )
                        .into_any_element(),
                ]
            },
            window,
            cx,
        ),
    ];

    docs_page(
        "Slider",
        "Picks a number, or a range with two thumbs, from a continuous scale.",
        demos,
        cx,
    )
}
