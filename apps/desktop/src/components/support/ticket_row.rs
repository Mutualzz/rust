use std::time::Duration;

use gpui::{AnyElement, App, FontWeight, SharedString, TransitionProperty, div, prelude::*, px};
use gpui_phosphor::{Icon, Weight};
use mutualzz_client::support::{SupportTicket, ticket_updated_text};
use mutualzz_ui::{ActiveTheme, KeyTarget, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::ticket_status_chip::ticket_status_chip;
use super::{SupportAction, support_category_icon};

const TRANSITION: Duration = Duration::from_millis(120);
const GAP: f32 = 3.0;
const PADDING: f32 = 2.5;
const RADIUS: f32 = 12.0;
const ACTIVE_ALPHA: f32 = 0.16;
const HOVER_ALPHA: f32 = 0.08;
const TILE_SIZE: f32 = 36.0;
const TILE_RADIUS: f32 = 10.0;
const TILE_ICON_SIZE: f32 = 19.0;
const TILE_ACTIVE_ALPHA: f32 = 0.22;
const TEXT_GAP: f32 = 1.25;
const FOCUS_RING_OFFSET: f32 = -2.0;

pub struct TicketRowProps<'ticket> {
    pub ticket: &'ticket SupportTicket,
    pub active: bool,
    pub status_label: String,
    pub caption: String,
    pub on_click: SupportAction,
}

pub fn ticket_row(props: TicketRowProps, cx: &App) -> AnyElement {
    let TicketRowProps {
        ticket,
        active,
        status_label,
        caption,
        on_click,
    } = props;
    let primary = cx.theme().colors.primary;
    let text_colors = cx.theme().typography.colors;
    let updated = ticket_updated_text(ticket, chrono::Utc::now().timestamp_millis());
    let key_click = on_click.clone();
    div()
        .id(SharedString::from(format!("ticket-row-{}", ticket.id)))
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_start()
        .w_full()
        .min_w_0()
        .gap(theme_spacing(GAP))
        .p(theme_spacing(PADDING))
        .rounded(px(RADIUS))
        .cursor_pointer()
        .user_select_none()
        .transition_properties(
            &[TransitionProperty::Background],
            TRANSITION,
            gpui::css_ease,
        )
        .map(|row| {
            if active {
                row.bg(primary.opacity(ACTIVE_ALPHA))
            } else {
                row.hover(move |style| style.bg(text_colors.primary.opacity(HOVER_ALPHA)))
            }
        })
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(TILE_SIZE))
                .rounded(px(TILE_RADIUS))
                .bg(if active {
                    primary.opacity(TILE_ACTIVE_ALPHA)
                } else {
                    text_colors.primary.opacity(HOVER_ALPHA)
                })
                .child(
                    Icon::new(support_category_icon(&ticket.category))
                        .weight(if active {
                            Weight::Fill
                        } else {
                            Weight::Regular
                        })
                        .size(px(TILE_ICON_SIZE))
                        .color(if active { primary } else { text_colors.primary }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(TEXT_GAP))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(if active {
                            FontWeight::BOLD
                        } else {
                            FontWeight::SEMIBOLD
                        })
                        .max_w_full()
                        .truncate()
                        .child(ticket.subject.clone()),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .max_w_full()
                        .truncate()
                        .child(format!("{caption} · {updated}")),
                )
                .child(ticket_status_chip(&ticket.status, status_label, cx)),
        )
        .child(
            KeyTarget::new(SharedString::from(format!("ticket-row-key-{}", ticket.id)))
                .radius(px(RADIUS))
                .ring_offset(FOCUS_RING_OFFSET)
                .on_click(move |_event, window, cx| key_click(window, cx)),
        )
        .on_click(move |_event, window, cx| on_click(window, cx))
        .into_any_element()
}
