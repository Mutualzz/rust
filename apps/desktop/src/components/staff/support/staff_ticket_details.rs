use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, StyledText, Window, div, prelude::*, px};
use mutualzz_client::staff::{StaffTicketUpdate, format_staff_date, support_status_key};
use mutualzz_client::support::{SupportTicket, support_category_key};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::support::ticket_split_view::ticket_divider_color;
use crate::components::support::ticket_status_chip::ticket_status_chip;

const DETAILS_WIDTH: f32 = 230.0;
const ROW_GAP: f32 = 0.75;
const COLUMN_GAP: f32 = 4.0;
const COLUMN_PADDING: f32 = 4.5;
const COMPACT_GAP_Y: f32 = 2.5;
const COMPACT_GAP_X: f32 = 5.5;
const COMPACT_PADDING_Y: f32 = 3.0;
const COMPACT_PADDING_X: f32 = 5.0;
const ACTIONS_GAP: f32 = 2.0;
const OPENED_DATE_FORMAT: &str = "MMM D, YYYY h:mm A";

pub type StaffTicketUpdateHandler = Rc<dyn Fn(StaffTicketUpdate, &mut Window, &mut App)>;

pub struct StaffTicketDetailsProps<'ticket> {
    pub ticket: &'ticket SupportTicket,
    pub account_id: Option<String>,
    pub compact: bool,
    pub updating: bool,
    pub on_update: StaffTicketUpdateHandler,
}

fn detail_text(text: impl Into<SharedString>) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .max_w_full()
        .child(text.into())
        .into_any_element()
}

fn detail_row(label_key: &str, content: AnyElement, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_start()
        .max_w_full()
        .gap(theme_spacing(ROW_GAP))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .child(t(label_key)),
        )
        .child(content)
        .into_any_element()
}

fn user_text(ticket: &SupportTicket) -> AnyElement {
    let name = ticket
        .user
        .global_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .map(|name| format!("{name} "))
        .unwrap_or_default();
    let bold = (!name.is_empty()).then(|| (0..name.len(), FontWeight::BOLD.into()));
    div()
        .typography(TypographyLevel::BodySm)
        .max_w_full()
        .child(StyledText::new(format!("{name}@{}", ticket.user.username)).with_highlights(bold))
        .into_any_element()
}

fn assignment(ticket: &SupportTicket, account_id: &str) -> (&'static str, StaffTicketUpdate) {
    if ticket.is_assigned_to(account_id) {
        ("staff:support.unassign", StaffTicketUpdate::Assignee(None))
    } else {
        (
            "staff:support.assignToMe",
            StaffTicketUpdate::Assignee(Some(account_id.to_owned())),
        )
    }
}

fn action_button(
    id: &'static str,
    label_key: &str,
    color: Color,
    update: StaffTicketUpdate,
    props: &StaffTicketDetailsProps,
) -> AnyElement {
    let on_update = props.on_update.clone();
    Button::new(
        id,
        t(label_key),
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: Variant::Soft,
            color: color.into(),
            full_width: !props.compact,
            disabled: props.updating,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, window, cx| on_update(update.clone(), window, cx))
    .into_any_element()
}

pub fn staff_ticket_details(props: StaffTicketDetailsProps, cx: &App) -> AnyElement {
    let ticket = props.ticket;
    let assignee = ticket
        .assigned_to
        .as_ref()
        .map(|assignee| assignee.display_name().to_owned())
        .unwrap_or_else(|| t("staff:support.unassigned"));
    let mut actions = Vec::new();
    if let Some(account_id) = &props.account_id {
        let (label_key, update) = assignment(ticket, account_id);
        actions.push(action_button(
            "staff-ticket-assign",
            label_key,
            Color::Neutral,
            update,
            &props,
        ));
    }
    if ticket.is_pending() {
        actions.push(action_button(
            "staff-ticket-resolve",
            "staff:support.resolve",
            Color::Success,
            StaffTicketUpdate::Status("resolved".to_owned()),
            &props,
        ));
        actions.push(action_button(
            "staff-ticket-close",
            "staff:support.close",
            Color::Danger,
            StaffTicketUpdate::Status("closed".to_owned()),
            &props,
        ));
    }
    let platform = ticket
        .platform_text()
        .map(|platform| detail_row("staff:support.details.platform", detail_text(platform), cx));
    div()
        .id("staff-ticket-details")
        .flex()
        .flex_none()
        .min_h_0()
        .border_color(ticket_divider_color(cx))
        .map(|details| {
            if props.compact {
                details
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .w_full()
                    .gap_x(theme_spacing(COMPACT_GAP_X))
                    .gap_y(theme_spacing(COMPACT_GAP_Y))
                    .px(theme_spacing(COMPACT_PADDING_X))
                    .py(theme_spacing(COMPACT_PADDING_Y))
                    .border_b_1()
            } else {
                details
                    .flex_col()
                    .w(px(DETAILS_WIDTH))
                    .h_full()
                    .overflow_y_scroll()
                    .gap(theme_spacing(COLUMN_GAP))
                    .p(theme_spacing(COLUMN_PADDING))
                    .border_l_1()
            }
        })
        .child(detail_row(
            "staff:support.details.user",
            user_text(ticket),
            cx,
        ))
        .child(detail_row(
            "staff:support.details.status",
            ticket_status_chip(&ticket.status, t(&support_status_key(&ticket.status)), cx),
            cx,
        ))
        .child(detail_row(
            "staff:support.details.category",
            detail_text(t(&support_category_key(&ticket.category))),
            cx,
        ))
        .children(platform)
        .child(detail_row(
            "staff:support.details.opened",
            detail_text(format_staff_date(&ticket.created_at, OPENED_DATE_FORMAT)),
            cx,
        ))
        .child(detail_row(
            "staff:support.details.assignee",
            detail_text(assignee),
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_none()
                .map(|row| {
                    if props.compact {
                        row.flex_row().flex_wrap()
                    } else {
                        row.flex_col()
                    }
                })
                .gap(theme_spacing(ACTIONS_GAP))
                .children(actions),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigning_toggles_for_the_viewer() {
        let ticket: SupportTicket = serde_json::from_value(serde_json::json!({
            "id": "1",
            "category": "bug",
            "subject": "Crash",
            "status": "open",
            "user": { "id": "2", "username": "bob" },
            "assignedTo": { "id": "7", "username": "mod" },
        }))
        .expect("ticket");
        assert_eq!(
            assignment(&ticket, "7"),
            ("staff:support.unassign", StaffTicketUpdate::Assignee(None))
        );
        assert_eq!(
            assignment(&ticket, "8"),
            (
                "staff:support.assignToMe",
                StaffTicketUpdate::Assignee(Some("8".to_owned()))
            )
        );
    }
}
