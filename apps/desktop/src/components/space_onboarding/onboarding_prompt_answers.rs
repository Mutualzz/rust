use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, accesskit, div, prelude::*};
use mutualzz_client::space_onboarding::toggle_answer;
use mutualzz_ui::{Select, SelectOption, SelectProps};
use mutualzz_ui_core::Color;

use super::onboarding_answer_tile::{
    OnboardingAnswerTileProps, TileRole, onboarding_answer_grid, onboarding_answer_tile,
};

pub type AnswersChangeHandler = Rc<dyn Fn(Vec<String>, &mut Window, &mut App)>;

pub struct PromptAnswerOption {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub icon: Option<AnyElement>,
}

pub struct OnboardingPromptAnswersProps {
    pub id: SharedString,
    pub title: String,
    pub dropdown: bool,
    pub single_select: bool,
    pub options: Vec<PromptAnswerOption>,
    pub selected: Vec<String>,
    pub disabled: bool,
    pub columns: Option<u16>,
    pub on_change: AnswersChangeHandler,
}

pub fn onboarding_prompt_answers(props: OnboardingPromptAnswersProps, cx: &App) -> AnyElement {
    let OnboardingPromptAnswersProps {
        id,
        title,
        dropdown,
        single_select,
        options,
        selected,
        disabled,
        columns,
        on_change,
    } = props;
    if dropdown {
        let select_options: Vec<SelectOption> = options
            .iter()
            .map(|option| SelectOption {
                value: option.key.clone().into(),
                label: option.title.clone().into(),
                variant: None,
                content: None,
            })
            .collect();
        let select_props = SelectProps {
            color: Color::Neutral.into(),
            disabled,
            ..SelectProps::default()
        };
        let select_id = SharedString::from(format!("{id}-dropdown"));
        let placeholder = t("space:onboarding.flow.dropdownPlaceholder");
        return if single_select {
            Select::new(
                select_id,
                select_props,
                select_options,
                selected.first().cloned().map(SharedString::from),
            )
            .placeholder(placeholder)
            .on_change(move |value, window, cx| on_change(vec![value.to_string()], window, cx))
            .into_any_element()
        } else {
            Select::multiple(
                select_id,
                select_props,
                select_options,
                selected.iter().cloned().map(SharedString::from).collect(),
            )
            .placeholder(placeholder)
            .on_change_multiple(move |values, window, cx| {
                on_change(
                    values.into_iter().map(|value| value.to_string()).collect(),
                    window,
                    cx,
                )
            })
            .into_any_element()
        };
    }
    let tiles = options
        .into_iter()
        .enumerate()
        .map(|(index, option)| {
            let is_selected = selected.contains(&option.key);
            let selected = selected.clone();
            let on_change = on_change.clone();
            let key = option.key.clone();
            onboarding_answer_tile(
                SharedString::from(format!("{id}-option-{index}")),
                OnboardingAnswerTileProps {
                    title: option.title.into(),
                    description: option
                        .description
                        .filter(|description| !description.is_empty())
                        .map(SharedString::from),
                    icon: option.icon,
                    selected: is_selected,
                    dashed: false,
                    disabled,
                    role: Some(if single_select {
                        TileRole::Radio
                    } else {
                        TileRole::Checkbox
                    }),
                    on_click: Rc::new(move |window, cx| {
                        on_change(toggle_answer(single_select, &selected, &key), window, cx)
                    }),
                },
                cx,
            )
        })
        .collect();
    div()
        .id(id)
        .role(if single_select {
            accesskit::Role::RadioGroup
        } else {
            accesskit::Role::Group
        })
        .aria_label(title)
        .child(onboarding_answer_grid(columns, tiles))
        .into_any_element()
}
