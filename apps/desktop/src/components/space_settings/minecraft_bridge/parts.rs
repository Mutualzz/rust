use gpui::{AnyElement, App, ClickEvent, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::settings::settings_card::{card_heading, settings_card};

const CHECK_ICON_SIZE: f32 = 18.0;

pub(super) type PressHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub(super) fn checklist_item(
    id: &'static str,
    done: bool,
    label: String,
    on_press: Option<PressHandler>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .when_some(on_press.filter(|_handler| !done), |item, on_press| {
            item.cursor_pointer().on_click(on_press)
        })
        .child(if done {
            Icon::new(IconName::CheckCircle)
                .weight(Weight::Fill)
                .size(px(CHECK_ICON_SIZE))
        } else {
            Icon::new(IconName::Circle).size(px(CHECK_ICON_SIZE))
        })
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .when(done, |text| text.font_weight(FontWeight::BOLD))
                .when(!done, |text| text.text_color(muted))
                .child(label),
        )
        .into_any_element()
}

pub(super) fn bridge_section(
    title: String,
    description: Option<String>,
    children: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    settings_card(cx)
        .children(card_heading(
            Some(title.into()),
            description.map(Into::into),
            cx,
        ))
        .children(children)
        .into_any_element()
}

pub(super) const BRIDGE_CARD_SPACING: f32 = 2.0;

pub(super) fn bridge_card(spacing: f32, children: Vec<AnyElement>, cx: &App) -> AnyElement {
    settings_card(cx)
        .gap(theme_spacing(spacing))
        .children(children)
        .into_any_element()
}

pub(super) fn notice_card(children: Vec<AnyElement>, cx: &App) -> AnyElement {
    settings_card(cx).children(children).into_any_element()
}
