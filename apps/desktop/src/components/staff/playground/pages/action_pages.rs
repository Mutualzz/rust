use gpui::{AnyElement, App, SharedString, Window, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    Button, ButtonGroup, ButtonGroupProps, ButtonProps, IconButton, IconButtonProps,
};
use mutualzz_ui_core::{Color, Orientation, Size, SizeValue, Variant};

use super::{StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, KnobValue, ORIENTATIONS, PLAYGROUND_COLORS, PLAYGROUND_SIZES, PLAYGROUND_VARIANTS,
    PreviewThemeMode, StyleChange, StyleValues, capitalize, docs_page, knob_select, knob_switch,
    style_knobs,
};

const BUTTON_ICON_SIZE: f32 = 14.0;

fn heart() -> Icon {
    Icon::new(IconName::Heart).weight(Weight::Fill)
}

#[derive(Debug, Clone, Copy)]
struct ButtonKnobs {
    variant: Variant,
    color: Color,
    size: Size,
    disabled: bool,
    loading: bool,
    decorators: bool,
}

impl StyledKnobs for ButtonKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        match change {
            StyleChange::Variant(variant) => self.variant = variant,
            StyleChange::Color(color) => self.color = color,
            StyleChange::Size(size) => self.size = size,
        }
    }
}

pub(super) fn button_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-button-knobs", cx, |_window, _cx| ButtonKnobs {
        variant: Variant::Solid,
        color: Color::Primary,
        size: Size::Md,
        disabled: false,
        loading: false,
        decorators: false,
    });
    let knobs = *state.read(cx);

    let mut knob_elements = style_knobs(
        "playground-button",
        StyleValues {
            variant: Some(knobs.variant),
            color: Some(knobs.color),
            size: Some(knobs.size),
        },
        style_handler(&state),
        cx,
    );
    knob_elements.push(knob_switch(
        "playground-button-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-button-loading",
        "loading",
        knobs.loading,
        flag_handler(&state, |knobs| &mut knobs.loading),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-button-decorators",
        "decorators",
        knobs.decorators,
        flag_handler(&state, |knobs| &mut knobs.decorators),
        cx,
    ));

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                let button = Button::new(
                    "playground-button-preview",
                    "Button",
                    ButtonProps {
                        variant: knobs.variant,
                        color: knobs.color.into(),
                        size: SizeValue::Size(knobs.size),
                        disabled: knobs.disabled,
                        loading: knobs.loading,
                        ..ButtonProps::default()
                    },
                );
                let button = if knobs.decorators {
                    button
                        .start_decorator(Icon::new(IconName::Plus))
                        .end_decorator(Icon::new(IconName::ArrowRight))
                } else {
                    button
                };
                vec![button.into_any_element()]
            },
            window,
            cx,
        ),
        Demo::new("Variants").render(
            preview,
            |_window, _cx| {
                PLAYGROUND_VARIANTS
                    .iter()
                    .map(|variant| {
                        Button::new(
                            SharedString::from(format!(
                                "playground-button-variant-{}",
                                variant.knob_name()
                            )),
                            capitalize(variant.knob_name()),
                            ButtonProps {
                                variant: *variant,
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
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
                        Button::new(
                            SharedString::from(format!(
                                "playground-button-color-{}",
                                color.knob_name()
                            )),
                            capitalize(color.knob_name()),
                            ButtonProps {
                                color: (*color).into(),
                                ..ButtonProps::default()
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
            |_window, _cx| {
                PLAYGROUND_SIZES
                    .iter()
                    .map(|size| {
                        Button::new(
                            SharedString::from(format!(
                                "playground-button-size-{}",
                                size.knob_name()
                            )),
                            capitalize(size.knob_name()),
                            ButtonProps {
                                size: SizeValue::Size(*size),
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("Loading and disabled")
            .description("Loading replaces the content with a spinner and blocks clicks.")
            .render(
                preview,
                |_window, _cx| {
                    vec![
                        Button::new(
                            "playground-button-loading-solid",
                            "Saving",
                            ButtonProps {
                                loading: true,
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element(),
                        Button::new(
                            "playground-button-loading-outlined",
                            "Saving",
                            ButtonProps {
                                loading: true,
                                variant: Variant::Outlined,
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element(),
                        Button::new(
                            "playground-button-disabled-solid",
                            "Disabled",
                            ButtonProps {
                                disabled: true,
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element(),
                        Button::new(
                            "playground-button-disabled-soft",
                            "Disabled",
                            ButtonProps {
                                disabled: true,
                                variant: Variant::Soft,
                                ..ButtonProps::default()
                            },
                        )
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
        Demo::new("App wrapper")
            .description(
                "@components/Button defaults color to the theme's text color. Left is the app wrapper, right is raw ui-web, both with no props.",
            )
            .render(
                preview,
                |_window, _cx| {
                    vec![
                        Button::new(
                            "playground-button-app",
                            "App Button",
                            crate::components::button::default_props(),
                        )
                        .into_any_element(),
                        Button::new(
                            "playground-button-ui-web",
                            "ui-web Button",
                            ButtonProps::default(),
                        )
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Button",
        "Buttons trigger an action. Pick the variant by emphasis: solid for the main action, plain for the least important.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy)]
struct IconButtonKnobs {
    variant: Variant,
    color: Color,
    size: Size,
    disabled: bool,
    loading: bool,
}

impl StyledKnobs for IconButtonKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        match change {
            StyleChange::Variant(variant) => self.variant = variant,
            StyleChange::Color(color) => self.color = color,
            StyleChange::Size(size) => self.size = size,
        }
    }
}

pub(super) fn icon_button_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-icon-button-knobs", cx, |_window, _cx| {
        IconButtonKnobs {
            variant: Variant::Soft,
            color: Color::Neutral,
            size: Size::Md,
            disabled: false,
            loading: false,
        }
    });
    let knobs = *state.read(cx);

    let mut knob_elements = style_knobs(
        "playground-icon-button",
        StyleValues {
            variant: Some(knobs.variant),
            color: Some(knobs.color),
            size: Some(knobs.size),
        },
        style_handler(&state),
        cx,
    );
    knob_elements.push(knob_switch(
        "playground-icon-button-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-icon-button-loading",
        "loading",
        knobs.loading,
        flag_handler(&state, |knobs| &mut knobs.loading),
        cx,
    ));

    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    IconButton::new(
                        "playground-icon-button-preview",
                        heart(),
                        IconButtonProps {
                            variant: knobs.variant,
                            color: knobs.color.into(),
                            size: SizeValue::Size(knobs.size),
                            disabled: knobs.disabled,
                            loading: knobs.loading,
                            ..IconButtonProps::default()
                        },
                    )
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Variants").render(
            preview,
            |_window, _cx| {
                PLAYGROUND_VARIANTS
                    .iter()
                    .map(|variant| {
                        IconButton::new(
                            SharedString::from(format!(
                                "playground-icon-button-variant-{}",
                                variant.knob_name()
                            )),
                            heart(),
                            IconButtonProps {
                                variant: *variant,
                                ..IconButtonProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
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
                        IconButton::new(
                            SharedString::from(format!(
                                "playground-icon-button-color-{}",
                                color.knob_name()
                            )),
                            heart(),
                            IconButtonProps {
                                color: (*color).into(),
                                variant: Variant::Soft,
                                ..IconButtonProps::default()
                            },
                        )
                        .into_any_element()
                    })
                    .collect()
            },
            window,
            cx,
        ),
        Demo::new("App wrapper")
            .description(
                "@components/IconButton defaults to plain with the theme's text color. Left is the app wrapper, right is raw ui-web, both with no props.",
            )
            .render(
                preview,
                |_window, cx| {
                    vec![
                        IconButton::new(
                            "playground-icon-button-app",
                            heart(),
                            crate::components::icon_button::default_props(cx),
                        )
                        .into_any_element(),
                        IconButton::new(
                            "playground-icon-button-ui-web",
                            heart(),
                            IconButtonProps::default(),
                        )
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "IconButton",
        "A square button holding only an icon. Always give it an aria-label.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy)]
struct ButtonGroupKnobs {
    variant: Variant,
    color: Color,
    size: Size,
    orientation: Orientation,
    disabled: bool,
}

impl StyledKnobs for ButtonGroupKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        match change {
            StyleChange::Variant(variant) => self.variant = variant,
            StyleChange::Color(color) => self.color = color,
            StyleChange::Size(size) => self.size = size,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alignment {
    Left,
    Center,
    Right,
}

struct ToggleState {
    alignment: Alignment,
    formats: Vec<&'static str>,
}

const ALIGNMENTS: [(Alignment, &str, IconName); 3] = [
    (Alignment::Left, "left", IconName::TextAlignLeft),
    (Alignment::Center, "center", IconName::TextAlignCenter),
    (Alignment::Right, "right", IconName::TextAlignRight),
];

const FORMATS: [(&str, &str); 3] = [
    ("bold", "Bold"),
    ("italic", "Italic"),
    ("underline", "Underline"),
];

pub(super) fn button_group_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-button-group-knobs", cx, |_window, _cx| {
        ButtonGroupKnobs {
            variant: Variant::Outlined,
            color: Color::Primary,
            size: Size::Md,
            orientation: Orientation::Horizontal,
            disabled: false,
        }
    });
    let toggles = window.use_keyed_state("playground-button-group-toggles", cx, |_window, _cx| {
        ToggleState {
            alignment: Alignment::Left,
            formats: vec!["bold"],
        }
    });
    let knobs = *state.read(cx);
    let alignment = toggles.read(cx).alignment;
    let formats = toggles.read(cx).formats.clone();

    let mut knob_elements = style_knobs(
        "playground-button-group",
        StyleValues {
            variant: Some(knobs.variant),
            color: Some(knobs.color),
            size: Some(knobs.size),
        },
        style_handler(&state),
        cx,
    );
    let orientation_state = state.clone();
    knob_elements.push(knob_select(
        "playground-button-group-orientation",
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
    knob_elements.push(knob_switch(
        "playground-button-group-disabled",
        "disabled",
        knobs.disabled,
        flag_handler(&state, |knobs| &mut knobs.disabled),
        cx,
    ));

    let alignment_toggles = toggles.clone();
    let format_toggles = toggles.clone();
    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                let group = ["One", "Two", "Three"].iter().fold(
                    ButtonGroup::new(ButtonGroupProps {
                        variant: knobs.variant,
                        color: knobs.color.into(),
                        orientation: knobs.orientation,
                        disabled: knobs.disabled,
                        ..ButtonGroupProps::default()
                    }),
                    |group, label| {
                        group.item(Button::new(
                            SharedString::from(format!("playground-button-group-{label}")),
                            *label,
                            ButtonProps {
                                variant: knobs.variant,
                                color: knobs.color.into(),
                                size: SizeValue::Size(knobs.size),
                                disabled: knobs.disabled,
                                ..ButtonProps::default()
                            },
                        ))
                    },
                );
                vec![group.into_any_element()]
            },
            window,
            cx,
        ),
        Demo::new("Exclusive toggle")
            .description("One value at a time, like a radio group.")
            .render(
                preview,
                move |_window, _cx| {
                    let group = ALIGNMENTS.iter().fold(
                        ButtonGroup::new(ButtonGroupProps {
                            variant: Variant::Soft,
                            color: Color::Neutral.into(),
                            ..ButtonGroupProps::default()
                        }),
                        |group, (value, name, icon)| {
                            let value = *value;
                            let toggles = alignment_toggles.clone();
                            group.item(
                                Button::new(
                                    SharedString::from(format!(
                                        "playground-button-group-align-{name}"
                                    )),
                                    "",
                                    ButtonProps {
                                        variant: Variant::Soft,
                                        color: Color::Neutral.into(),
                                        selected: alignment == value,
                                        ..ButtonProps::default()
                                    },
                                )
                                .content(Icon::new(*icon).size(px(BUTTON_ICON_SIZE)))
                                .on_click(
                                    move |_event, _window, cx| {
                                        set_knobs(&toggles, cx, |toggles| toggles.alignment = value)
                                    },
                                ),
                            )
                        },
                    );
                    vec![group.into_any_element()]
                },
                window,
                cx,
            ),
        Demo::new("Multiple toggle")
            .description("Any number of values.")
            .render(
                preview,
                move |_window, _cx| {
                    let group = FORMATS.iter().fold(
                        ButtonGroup::new(ButtonGroupProps {
                            variant: Variant::Outlined,
                            ..ButtonGroupProps::default()
                        }),
                        |group, (value, label)| {
                            let value: &'static str = value;
                            let toggles = format_toggles.clone();
                            group.item(
                                Button::new(
                                    SharedString::from(format!(
                                        "playground-button-group-format-{value}"
                                    )),
                                    *label,
                                    ButtonProps {
                                        variant: Variant::Outlined,
                                        selected: formats.contains(&value),
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        set_knobs(&toggles, cx, |toggles| {
                                            if let Some(index) = toggles
                                                .formats
                                                .iter()
                                                .position(|format| *format == value)
                                            {
                                                toggles.formats.remove(index);
                                            } else {
                                                toggles.formats.push(value);
                                            }
                                        })
                                    },
                                ),
                            )
                        },
                    );
                    vec![group.into_any_element()]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "ButtonGroup",
        "Groups related buttons. With toggleable it works as a segmented control.",
        demos,
        cx,
    )
}
