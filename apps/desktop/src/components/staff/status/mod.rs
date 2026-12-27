pub mod staff_incident_composer;
pub mod staff_incident_item;
pub mod staff_maintenance_card;

use gpui::{AnyElement, App, SharedString, div, prelude::*};
use mutualzz_ui::{ActiveTheme, SelectOption, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

pub fn staff_status_field(label: String, control: impl IntoElement, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(theme_spacing(0.5))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .child(label),
        )
        .child(control)
        .into_any_element()
}

pub fn status_select_options<Item: Copy>(
    items: &[Item],
    value: impl Fn(Item) -> &'static str,
    label_key: impl Fn(Item) -> &'static str,
) -> Vec<SelectOption> {
    items
        .iter()
        .map(|item| SelectOption {
            value: SharedString::new_static(value(*item)),
            label: mutualzz_i18n::t(label_key(*item)).into(),
            variant: None,
            content: None,
        })
        .collect()
}
