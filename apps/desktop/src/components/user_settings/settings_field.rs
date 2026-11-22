use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, ElementId, FontWeight, Window, div, prelude::*, px};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerProps, PaperProps,
    PaperVariant, Select, SelectOption, SelectProps, Slider, SliderProps, StyledTypography, Switch,
    SwitchProps, divider, paper,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use crate::components::button;

const SECTION_TITLE_SIZE: f32 = 20.0;
const SECTION_RADIUS: f32 = 10.0;
const DIVIDER_OPACITY: f32 = 0.25;

pub fn settings_section(title: &str, rows: Vec<AnyElement>, cx: &App) -> gpui::Div {
    settings_section_described(title, None, rows, cx)
}

pub fn settings_section_described(
    title: &str,
    description: Option<&str>,
    rows: Vec<AnyElement>,
    cx: &App,
) -> gpui::Div {
    let muted = cx.theme().typography.colors.muted;
    let title = gpui::SharedString::from(title.to_owned());
    let description =
        description.map(|description| gpui::SharedString::from(description.to_owned()));
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .when(!title.is_empty(), |section| {
            section.child(div().text_size(px(SECTION_TITLE_SIZE)).child(title))
        })
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    ..PaperProps::default()
                },
                cx,
            )
            .flex_col()
            .rounded(px(SECTION_RADIUS))
            .py(theme_spacing(3.0))
            .px(theme_spacing(4.0))
            .gap(theme_spacing(3.0))
            .children(description.map(|description| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(description)
            }))
            .children(rows.into_iter().enumerate().flat_map(|(index, row)| {
                let separator = (index > 0).then(|| {
                    divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(DIVIDER_OPACITY)
                    .into_any_element()
                });
                separator.into_iter().chain(std::iter::once(row))
            })),
        )
}

fn row_text(title: &str, description: Option<&str>, cx: &App) -> gpui::Div {
    let muted = cx.theme().typography.colors.muted;
    let title = gpui::SharedString::from(title.to_owned());
    let description =
        description.map(|description| gpui::SharedString::from(description.to_owned()));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(theme_spacing(0.5))
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .children(description.map(|description| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(description)
        }))
}

pub fn settings_select_field(
    id: impl Into<gpui::ElementId>,
    title: &str,
    description: Option<&str>,
    value: &str,
    options: &[(&str, &str)],
    on_change: impl Fn(gpui::SharedString, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    settings_select_field_owned(
        id,
        title,
        description,
        value.to_owned(),
        options
            .iter()
            .map(|(option_value, label)| ((*option_value).to_owned(), (*label).to_owned().into()))
            .collect(),
        on_change,
        cx,
    )
}

pub fn settings_select_field_owned(
    id: impl Into<gpui::ElementId>,
    title: &str,
    description: Option<&str>,
    value: String,
    options: Vec<(String, gpui::SharedString)>,
    on_change: impl Fn(gpui::SharedString, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(row_text(title, description, cx))
        .child(
            Select::new(
                id,
                SelectProps::default(),
                options
                    .into_iter()
                    .map(|(option_value, label)| SelectOption {
                        value: option_value.into(),
                        label,
                        variant: None,
                        content: None,
                    })
                    .collect(),
                Some(value.into()),
            )
            .on_change(on_change),
        )
}

#[derive(Default)]
struct SliderFieldState {
    local_value: Option<f32>,
    generation: u64,
}

pub type SliderCommit = Rc<dyn Fn(f32, &mut App)>;

pub struct SliderFieldProps {
    pub title: gpui::SharedString,
    pub description: Option<gpui::SharedString>,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub format_value: fn(f32) -> String,
    pub commit_debounce: Duration,
    pub on_change: SliderCommit,
}

pub fn settings_slider_field(
    id: impl Into<ElementId>,
    props: SliderFieldProps,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = id.into();
    let state = window.use_keyed_state(
        ElementId::from((id.clone(), "field")),
        cx,
        |_window, _cx| SliderFieldState::default(),
    );
    let shown_value = state.read(cx).local_value.unwrap_or(props.value);
    let muted = cx.theme().typography.colors.muted;
    let change_state = state.clone();
    let change_commit = props.on_change.clone();
    let debounce = props.commit_debounce;
    let committed_state = state.clone();
    let committed_commit = props.on_change.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(2.0))
                .child(row_text(&props.title, props.description.as_deref(), cx))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child((props.format_value)(shown_value)),
                ),
        )
        .child(
            Slider::new(
                id,
                SliderProps {
                    min: props.min,
                    max: props.max,
                    step: props.step,
                    ..SliderProps::default()
                },
                shown_value,
            )
            .on_change(move |value, _window, cx| {
                let generation = change_state.update(cx, |state, cx| {
                    state.local_value = Some(value);
                    state.generation += 1;
                    cx.notify();
                    state.generation
                });
                let timer_state = change_state.clone();
                let commit = change_commit.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(debounce).await;
                    cx.update(|cx| {
                        let pending = timer_state.update(cx, |state, cx| {
                            if state.generation != generation {
                                return None;
                            }
                            cx.notify();
                            state.local_value.take()
                        });
                        if let Some(value) = pending {
                            commit(value, cx);
                        }
                    });
                })
                .detach();
            })
            .on_change_committed(move |_value, _window, cx| {
                let pending = committed_state.update(cx, |state, cx| {
                    state.generation += 1;
                    cx.notify();
                    state.local_value.take()
                });
                if let Some(value) = pending {
                    committed_commit(value, cx);
                }
            }),
        )
}

pub fn settings_action_row(
    id: impl Into<ElementId>,
    title: &str,
    description: Option<&str>,
    action_label: &str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    settings_action_row_colored(id, title, description, action_label, None, on_click, cx)
}

pub enum ActionRowDescription {
    Text(gpui::SharedString),
    Element(AnyElement),
}

pub struct ActionRowProps {
    pub id: ElementId,
    pub title: gpui::SharedString,
    pub description: Option<ActionRowDescription>,
    pub action_label: gpui::SharedString,
    pub action_color: Option<Color>,
    pub action_disabled: bool,
}

pub fn settings_action_row_with(
    props: ActionRowProps,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let default_props = button::default_props();
    let description = props.description.map(|description| match description {
        ActionRowDescription::Text(text) => div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(text)
            .into_any_element(),
        ActionRowDescription::Element(element) => element,
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(props.title),
                )
                .children(description),
        )
        .child(
            Button::new(
                props.id,
                props.action_label,
                ButtonProps {
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    color: props
                        .action_color
                        .map_or(default_props.color, ButtonColor::from),
                    disabled: props.action_disabled,
                    ..default_props
                },
            )
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .into_any_element()
}

pub fn settings_action_row_colored(
    id: impl Into<ElementId>,
    title: &str,
    description: Option<&str>,
    action_label: &str,
    action_color: Option<Color>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    let default_props = button::default_props();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .child(row_text(title, description, cx))
        .child(
            Button::new(
                id,
                action_label.to_owned(),
                ButtonProps {
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    color: action_color.map_or(default_props.color, ButtonColor::from),
                    ..default_props
                },
            )
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
}

pub fn settings_toggle_row(
    id: impl Into<ElementId>,
    title: &str,
    description: Option<&str>,
    checked: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    settings_toggle_row_with(
        id,
        ToggleRowProps {
            title: title.to_owned().into(),
            description: description.map(|description| description.to_owned().into()),
            checked,
            disabled: false,
            before_switch: None,
            description_danger: None,
        },
        on_change,
        cx,
    )
}

pub struct ToggleRowProps {
    pub title: gpui::SharedString,
    pub description: Option<gpui::SharedString>,
    pub checked: bool,
    pub disabled: bool,
    pub before_switch: Option<AnyElement>,
    pub description_danger: Option<gpui::SharedString>,
}

pub fn settings_toggle_row_with(
    id: impl Into<ElementId>,
    props: ToggleRowProps,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    let ToggleRowProps {
        title,
        description,
        checked,
        disabled,
        before_switch,
        description_danger,
    } = props;
    let muted = cx.theme().typography.colors.muted;
    let danger = cx.theme().colors.danger;
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .children(description.map(|description| {
                    let highlights = description_danger
                        .and_then(|danger_text| {
                            description
                                .find(danger_text.as_ref())
                                .map(|start| start..start + danger_text.len())
                        })
                        .map(|range| {
                            (
                                range,
                                gpui::HighlightStyle {
                                    color: Some(danger),
                                    font_weight: Some(FontWeight::BOLD),
                                    ..gpui::HighlightStyle::default()
                                },
                            )
                        });
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(gpui::StyledText::new(description).with_highlights(highlights))
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .children(before_switch)
                .child(
                    Switch::new(
                        id,
                        SwitchProps {
                            checked,
                            disabled,
                            ..SwitchProps::default()
                        },
                    )
                    .on_change(on_change),
                ),
        )
}
