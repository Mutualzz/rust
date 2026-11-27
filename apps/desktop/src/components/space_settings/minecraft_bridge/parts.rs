use gpui::{AnyElement, App, ClickEvent, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Surface};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const CHECK_ICON_SIZE: f32 = 18.0;
const TAB_PADDING_X: f32 = 10.0;
const TAB_PADDING_Y: f32 = 5.0;
const TAB_RADIUS: f32 = 6.0;
const CARD_RADIUS: f32 = 10.0;

pub(super) fn checklist_item(
    id: &'static str,
    done: bool,
    label: String,
    on_press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .when(!done, |item| item.cursor_pointer().on_click(on_press))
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

pub(super) fn settings_tab(
    id: SharedString,
    label: String,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    div()
        .id(id)
        .px(px(TAB_PADDING_X))
        .py(px(TAB_PADDING_Y))
        .cursor_pointer()
        .user_select_none()
        .border_b_1()
        .border_color(gpui::transparent_black())
        .when(selected, |tab| {
            tab.border_color(text_colors.accent).rounded(px(TAB_RADIUS))
        })
        .when(!selected, |tab| {
            tab.hover(move |style| {
                style
                    .border_color(text_colors.muted)
                    .rounded(px(TAB_RADIUS))
            })
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

pub(super) fn outlined_card(cx: &App) -> Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded(px(CARD_RADIUS))
}

pub(super) fn bridge_section(
    title: String,
    description: Option<String>,
    children: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    outlined_card(cx)
        .gap(theme_spacing(2.0))
        .py(theme_spacing(2.5))
        .px(theme_spacing(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .when_some(description, |header, description| {
                    header.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(description),
                    )
                }),
        )
        .children(children)
        .into_any_element()
}

pub(super) fn bridge_card(children: Vec<AnyElement>, cx: &App) -> AnyElement {
    outlined_card(cx)
        .gap(theme_spacing(2.0))
        .py(theme_spacing(2.5))
        .px(theme_spacing(4.0))
        .children(children)
        .into_any_element()
}

pub(super) fn notice_card(children: Vec<AnyElement>, cx: &App) -> AnyElement {
    outlined_card(cx)
        .gap(theme_spacing(2.0))
        .py(theme_spacing(3.0))
        .px(theme_spacing(4.0))
        .children(children)
        .into_any_element()
}
