mod colors;
mod general;

pub(super) use colors::{colors_base_page, colors_feedback_page};
pub(super) use general::details_page;

use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::extract_primary_font_family;
use mutualzz_client::theme_creator::ThemeCreatorState;
use mutualzz_client::theme_creator::typography_groups::{
    TEXT_SCALE_DEFAULT, TEXT_SCALE_MAX, TEXT_SCALE_MIN, TEXT_SCALE_STEP, TypographyGroup,
};
use mutualzz_i18n::t;
use mutualzz_protocol::ApiTheme;
use mutualzz_ui::{
    ActiveTheme, InputColor, InputColorProps, Slider, SliderProps, StyledTypography,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::profile::editor::compact_font_picker::CompactFontPicker;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field, profile_inspector_group,
};
use crate::stores::theme_creator_store;

const WARNING_ICON_SIZE: f32 = 14.0;

pub(super) fn page_stack(gap: f32, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(gap))
        .children(children)
        .into_any_element()
}

pub(super) fn hint_lines(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|key| t(key))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) struct ColorField {
    pub id: &'static str,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub allow_gradient: bool,
    pub warning: Option<String>,
}

pub(super) fn color_field(
    field: ColorField,
    apply: impl Fn(&mut ThemeCreatorState, String) + 'static,
    cx: &App,
) -> AnyElement {
    let apply = Rc::new(apply);
    let warning_color = cx.theme().colors.warning;
    let control = InputColor::new(
        field.id,
        field.value,
        InputColorProps {
            size: SizeValue::Size(Size::Sm),
            full_width: true,
            show_random: true,
            allow_gradient: field.allow_gradient,
            ..InputColorProps::default()
        },
    )
    .on_change(move |color, _window, cx| {
        let apply = apply.clone();
        theme_creator_store::update(cx, |state| apply(state, color.to_string()));
    });
    let warning = field.warning.map(|warning| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .child(
                Icon::new(IconName::Warning)
                    .weight(Weight::Fill)
                    .size(px(WARNING_ICON_SIZE))
                    .color(warning_color),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(warning_color)
                    .child(warning),
            )
    });
    profile_inspector_field(
        InspectorField::new(field.id, field.label).hint(field.hint),
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(control)
                .children(warning)
                .into_any_element(),
        ),
        cx,
    )
}

pub(super) fn font_field(
    id: &'static str,
    rest: &RestClient,
    owner_id: Option<String>,
    values: &ApiTheme,
) -> AnyElement {
    let current = values.typography.font_family.clone().unwrap_or_default();
    let value = extract_primary_font_family(&current).unwrap_or_else(|| current.clone());
    CompactFontPicker {
        id: id.into(),
        label: t("settings:themeCreator.colors.appFont").into(),
        description: Some(t("settings:themeCreator.colors.appFontDescriptionShort").into()),
        owner_id,
        value: Some(value),
        allow_clear: false,
        rest: rest.clone(),
        on_change: Rc::new(move |family, _window, cx| {
            let Some(family) = family else {
                return;
            };
            theme_creator_store::update(cx, |state| {
                state.update_values(|values| values.typography.font_family = Some(family));
            });
        }),
    }
    .into_any_element()
}

fn group_id(group: TypographyGroup) -> &'static str {
    match group {
        TypographyGroup::Body => "body",
        TypographyGroup::Label => "label",
        TypographyGroup::Title => "title",
        TypographyGroup::Heading => "heading",
        TypographyGroup::Display => "display",
    }
}

pub(super) fn text_sizes(cx: &App) -> AnyElement {
    let state = theme_creator_store::read(cx);
    let fields: Vec<AnyElement> = TypographyGroup::ORDER
        .into_iter()
        .map(|group| {
            let scale = state.text_scale(group);
            let id = group_id(group);
            let reset: Option<InspectorAction> = (scale != TEXT_SCALE_DEFAULT).then(|| {
                Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
                    theme_creator_store::update(cx, |state| {
                        state.set_text_scale(group, TEXT_SCALE_DEFAULT)
                    });
                }) as InspectorAction
            });
            profile_inspector_field(
                InspectorField::new(
                    SharedString::from(format!("theme-creator-text-size-{id}")),
                    t(group.label_key()),
                )
                .hint(t(group.description_key()))
                .value(format!("{scale}%"))
                .on_reset(reset),
                Some(
                    Slider::new(
                        SharedString::from(format!("theme-creator-text-size-slider-{id}")),
                        SliderProps {
                            min: TEXT_SCALE_MIN as f32,
                            max: TEXT_SCALE_MAX as f32,
                            step: TEXT_SCALE_STEP as f32,
                            ..SliderProps::default()
                        },
                        scale as f32,
                    )
                    .on_change(move |value, _window, cx| {
                        theme_creator_store::update(cx, |state| {
                            state.set_text_scale(group, value.round() as u32)
                        });
                    })
                    .into_any_element(),
                ),
                cx,
            )
        })
        .collect();
    profile_inspector_group(t("settings:themeCreator.groups.textSizes"), fields, cx)
}
