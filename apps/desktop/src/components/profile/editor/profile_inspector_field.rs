use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, TooltipPlacement};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use mutualzz_ui::StyledNumerals;

const LABEL_OPACITY: f32 = 0.8;
const HEADER_MIN_HEIGHT: f32 = 24.0;
const HINT_ICON_SIZE: f32 = 13.0;
const HINT_OPACITY: f32 = 0.5;
const HINT_NUDGE: f32 = -1.0;
const GROUP_TITLE_SIZE: f32 = 10.5;

pub type InspectorAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct InspectorField {
    pub id: SharedString,
    pub label: SharedString,
    pub value: Option<AnyElement>,
    pub hint: Option<SharedString>,
    pub on_reset: Option<InspectorAction>,
    pub reset_label: Option<SharedString>,
}

impl InspectorField {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: None,
            hint: None,
            on_reset: None,
            reset_label: None,
        }
    }

    pub fn value(mut self, value: impl IntoElement) -> Self {
        self.value = Some(value.into_any_element());
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn on_reset(mut self, on_reset: Option<InspectorAction>) -> Self {
        self.on_reset = on_reset;
        self
    }

    pub fn reset_label(mut self, reset_label: impl Into<SharedString>) -> Self {
        self.reset_label = Some(reset_label.into());
        self
    }
}

pub fn inspector_field_label(label: impl Into<SharedString>) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .font_weight(FontWeight::BOLD)
        .opacity(LABEL_OPACITY)
        .child(label.into())
        .into_any_element()
}

pub fn profile_inspector_field(
    field: InspectorField,
    children: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let InspectorField {
        id,
        label,
        value,
        hint,
        on_reset,
        reset_label,
    } = field;
    let muted = cx.theme().typography.colors.muted;
    let primary = cx.theme().typography.colors.primary;
    let reset_label =
        reset_label.unwrap_or_else(|| t("settings:profile.inspector.fields.reset").into());
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.5))
                .min_h(px(HEADER_MIN_HEIGHT))
                .child(inspector_field_label(label))
                .children(hint.map(|hint| {
                    mutualzz_ui::Tooltip::new(
                        SharedString::from(format!("{id}-hint")),
                        mutualzz_ui::TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..crate::components::tooltip::props(hint)
                        },
                    )
                    .child(
                        div()
                            .flex()
                            .opacity(HINT_OPACITY)
                            .translate(px(0.0), px(HINT_NUDGE))
                            .child(
                                Icon::new(IconName::Info)
                                    .size(px(HINT_ICON_SIZE))
                                    .color(primary),
                            ),
                    )
                }))
                .child(div().flex_1())
                .children(value.map(|value| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .tabular_numbers()
                        .child(value)
                }))
                .children(on_reset.map(|on_reset| {
                    mutualzz_ui::Tooltip::new(
                        SharedString::from(format!("{id}-reset-tooltip")),
                        mutualzz_ui::TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..crate::components::tooltip::props(reset_label.clone())
                        },
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("{id}-reset")),
                            Icon::new(IconName::ArrowCounterClockwise),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Plain,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(reset_label.to_string())
                        .on_click(move |_event, window, cx| on_reset(window, cx)),
                    )
                })),
        )
        .children(children)
        .into_any_element()
}

pub fn profile_inspector_group(
    title: impl Into<SharedString>,
    children: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().typography.colors.muted)
                .text_size(px(GROUP_TITLE_SIZE))
                .letter_spacing(gpui::LetterSpacing::Em(0.08))
                .child(title.to_uppercase()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .children(children),
        )
        .into_any_element()
}
