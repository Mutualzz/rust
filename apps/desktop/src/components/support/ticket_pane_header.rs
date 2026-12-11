use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use super::SupportAction;
use super::ticket_split_view::{is_ticket_view_narrow, ticket_divider_color};
use crate::components::{icon_button, tooltip};

const GAP: f32 = 3.0;
const MIN_HEIGHT: f32 = 64.0;
const PADDING_Y: f32 = 2.5;
const PADDING_X: f32 = 5.0;
const TITLE_GAP: f32 = 0.5;

pub struct TicketPaneHeaderProps {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub trailing: Option<AnyElement>,
    pub on_back: SupportAction,
}

pub fn support_icon_button(
    id: &'static str,
    icon: IconName,
    label: String,
    on_click: SupportAction,
    cx: &App,
) -> Tooltip {
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        tooltip::props(label.clone()),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(label)
        .on_click(move |_event, window, cx| on_click(window, cx)),
    )
}

pub fn ticket_pane_header(props: TicketPaneHeaderProps, window: &Window, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let back = is_ticket_view_narrow(window).then(|| {
        support_icon_button(
            "ticket-pane-back",
            IconName::ArrowLeft,
            t("common:back"),
            props.on_back,
            cx,
        )
    });
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .gap(theme_spacing(GAP))
        .min_h(px(MIN_HEIGHT))
        .px(theme_spacing(PADDING_X))
        .py(theme_spacing(PADDING_Y))
        .border_b_1()
        .border_color(ticket_divider_color(cx))
        .children(back)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(TITLE_GAP))
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(props.title),
                )
                .children(props.subtitle.map(|subtitle| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(subtitle)
                })),
        )
        .children(props.trailing)
        .into_any_element()
}
