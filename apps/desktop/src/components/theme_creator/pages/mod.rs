mod colors;
mod general;

use std::rc::Rc;

use gpui::{AnyElement, App, Hsla, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::extract_primary_font_family;
use mutualzz_i18n::t;
use mutualzz_protocol::ApiTheme;
use mutualzz_ui::{InputColor, InputColorProps, StyledTypography};
use mutualzz_ui_core::{SizeValue, TypographyLevel, theme_spacing};

use crate::components::font_picker::google_font_picker::GoogleFontPicker;
use crate::components::input_with_label::{LabeledField, input_size, labeled_field};
use crate::stores::theme_creator_store;

pub(super) fn page_column(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .p(theme_spacing(4.0))
        .gap(theme_spacing(5.0))
        .children(children)
        .into_any_element()
}

pub(super) fn hint_line(icon: IconName, color: Hsla, text: String) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .typography(TypographyLevel::BodySm)
        .text_color(color)
        .child(Icon::new(icon).weight(Weight::Fill))
        .child(text)
        .into_any_element()
}

pub(super) fn description_with_hints(text: String, hints: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .child(text)
        .children(hints)
        .into_any_element()
}

pub(super) struct ColorField {
    pub id: &'static str,
    pub label_key: &'static str,
    pub description: Option<AnyElement>,
    pub required: bool,
    pub value: String,
    pub allow_gradient: bool,
}

pub(super) fn color_field(
    field: ColorField,
    apply: impl Fn(&mut ApiTheme, String) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let apply = Rc::new(apply);
    let control = InputColor::new(
        field.id,
        field.value,
        InputColorProps {
            size: SizeValue::Size(input_size(window)),
            full_width: true,
            show_random: true,
            allow_gradient: field.allow_gradient,
            ..InputColorProps::default()
        },
    )
    .on_change(move |color, _window, cx| {
        let apply = apply.clone();
        theme_creator_store::update(cx, |state| {
            state.update_values(|values| apply(values, color.to_string()))
        });
    })
    .into_any_element();
    labeled_field(
        LabeledField {
            label: SharedString::from(t(field.label_key)),
            description: field.description,
            required: field.required,
            api_error: None,
        },
        control,
        window,
        cx,
    )
}

pub(super) fn app_font_picker(
    id: &'static str,
    rest: &RestClient,
    owner_id: Option<String>,
    values: &ApiTheme,
) -> AnyElement {
    let current = values.typography.font_family.clone().unwrap_or_default();
    let value = extract_primary_font_family(&current).unwrap_or_else(|| current.clone());
    GoogleFontPicker {
        id: id.into(),
        label: t("settings:themeCreator.colors.appFont").into(),
        description: Some(t("settings:themeCreator.colors.appFontDescription").into()),
        owner_id,
        value: Some(value),
        allow_clear: false,
        rest: rest.clone(),
        on_change: Rc::new(move |family, _window, cx| {
            theme_creator_store::update(cx, |state| {
                state.update_values(|values| {
                    if let Some(family) = family {
                        values.typography.font_family = Some(family);
                    }
                })
            });
        }),
    }
    .into_any_element()
}
