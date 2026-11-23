use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, div};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Checkbox, CheckboxProps, InputProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel};

use super::super::page_stack;
use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field,
};
use crate::stores::theme_creator_store;
use mutualzz_client::theme_creator::ThemeCreatorState;

fn error_line(error: Option<String>, cx: &App) -> Option<AnyElement> {
    let danger = cx.theme().colors.danger;
    error.map(|error| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(danger)
            .child(error)
            .into_any_element()
    })
}

fn text_field(
    id: &'static str,
    label_key: &str,
    hint_key: &str,
    value: String,
    error: Option<String>,
    apply: fn(&mut ThemeCreatorState, String),
    cx: &App,
) -> AnyElement {
    let input = ControlledInput::new(
        id,
        ControlledInputKind::Single(InputProps {
            size: SizeValue::Size(Size::Sm),
            full_width: true,
            ..InputProps::default()
        }),
    )
    .value(value)
    .on_change(move |text, _window, cx| {
        let text = text.to_string();
        theme_creator_store::update(cx, |state| apply(state, text));
    });
    profile_inspector_field(
        InspectorField::new(id, t(label_key)).hint(t(hint_key)),
        Some(
            div()
                .flex()
                .flex_col()
                .child(input)
                .children(error_line(error, cx))
                .into_any_element(),
        ),
        cx,
    )
}

pub(in crate::components::theme_creator) fn details_page(cx: &App) -> AnyElement {
    let state = theme_creator_store::read(cx);
    let values = &state.values;
    let adaptive = values.adaptive;
    page_stack(
        3.0,
        vec![
            text_field(
                "theme-creator-name",
                "settings:themeCreator.details.themeName",
                "settings:themeCreator.details.themeNameDescription",
                values.name.clone(),
                state.errors.get("name").cloned(),
                |state, name| {
                    if state.values.name != name {
                        state.update_values(|values| values.name = name);
                    }
                },
                cx,
            ),
            text_field(
                "theme-creator-description",
                "settings:themeCreator.details.themeDescription",
                "settings:themeCreator.details.themeDescriptionHint",
                values.description.clone().unwrap_or_default(),
                state.errors.get("description").cloned(),
                |state, description| {
                    if state.values.description.as_deref().unwrap_or_default() != description {
                        state.update_values(|values| values.description = Some(description));
                    }
                },
                cx,
            ),
            Checkbox::new(
                "theme-creator-adaptive",
                CheckboxProps {
                    checked: adaptive,
                    size: SizeValue::Size(Size::Sm),
                    ..CheckboxProps::default()
                },
            )
            .label(t("settings:themeCreator.sidebar.adaptColorsAutomatically"))
            .on_change(|checked, _window, cx| {
                theme_creator_store::update(cx, |state| {
                    state.update_values(|values| values.adaptive = checked)
                });
            })
            .into_any_element(),
        ],
    )
}
