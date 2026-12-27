use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::status::{
    MAINTENANCE_DEFAULT_MINUTES, MAINTENANCE_REASON_MAX_LENGTH, MaintenanceRequest,
    StatusMaintenance, format_status_time, parse_maintenance_minutes,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, InputType,
    StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::staff_status_field;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::staff::spawn_staff_request;
use crate::components::status::status_page::refresh_status_queries;
use crate::components::status::with_reason;
use crate::components::toast;

const MINUTES_FIELD_WIDTH: f32 = 110.0;

pub struct StaffMaintenanceCard {
    rest: RestClient,
    maintenance: Option<StatusMaintenance>,
    minutes: Entity<InputState>,
    reason: Entity<InputState>,
    starting: bool,
    ending: bool,
    _subscriptions: Vec<Subscription>,
}

impl StaffMaintenanceCard {
    pub fn new(rest: RestClient, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let minutes = cx.new(|cx| {
            let mut input = InputState::new(cx).with_type(InputType::Number);
            input.set_content(MAINTENANCE_DEFAULT_MINUTES, window, cx);
            input
        });
        let reason = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(MAINTENANCE_REASON_MAX_LENGTH)
                .with_placeholder(t("staff:statusAdmin.maintenance.reasonPlaceholder"))
        });
        let subscriptions = [&minutes, &reason]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_card, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        Self {
            rest,
            maintenance: None,
            minutes,
            reason,
            starting: false,
            ending: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_maintenance(&mut self, maintenance: Option<StatusMaintenance>) {
        self.maintenance = maintenance;
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let Some(minutes) = parse_maintenance_minutes(self.minutes.read(cx).text()) else {
            return;
        };
        if self.starting {
            return;
        }
        let reason = self.reason.read(cx).text().trim().to_owned();
        let request = MaintenanceRequest {
            minutes,
            reason: (!reason.is_empty()).then_some(reason),
        };
        self.starting = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_start_maintenance(&request).await },
            |card: &mut Self, result, cx| {
                card.starting = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:statusAdmin.maintenance.started"), cx);
                        card.reason.update(cx, |input, cx| input.clear_content(cx));
                        refresh_status_queries(cx);
                    }
                    Err(_error) => toast::show_error(t("staff:statusAdmin.errors.generic"), cx),
                }
            },
            cx,
        );
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        if self.ending {
            return;
        }
        self.ending = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_end_maintenance().await },
            |card: &mut Self, result, cx| {
                card.ending = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:statusAdmin.maintenance.ended"), cx);
                        refresh_status_queries(cx);
                    }
                    Err(_error) => toast::show_error(t("staff:statusAdmin.errors.generic"), cx),
                }
            },
            cx,
        );
    }

    fn running(&self, maintenance: &StatusMaintenance, cx: &mut Context<Self>) -> AnyElement {
        let text = t_args(
            "staff:statusAdmin.maintenance.running",
            &[("time", &format_status_time("h:mm A", maintenance.ends_at))],
        );
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex_1()
                    .typography(TypographyLevel::BodySm)
                    .child(with_reason(text, maintenance.reason.as_deref())),
            )
            .child(
                Button::new(
                    "staff-status-maintenance-end",
                    t("staff:statusAdmin.maintenance.end"),
                    ButtonProps {
                        color: Color::Danger.into(),
                        variant: Variant::Soft,
                        disabled: self.ending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|card, _event, _window, cx| card.end(cx))),
            )
            .into_any_element()
    }

    fn start_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let valid_minutes = parse_maintenance_minutes(self.minutes.read(cx).text()).is_some();
        let full_width = InputProps {
            full_width: true,
            ..InputProps::default()
        };
        div()
            .flex()
            .flex_row()
            .items_end()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .w(px(MINUTES_FIELD_WIDTH))
                    .child(staff_status_field(
                        t("staff:statusAdmin.maintenance.minutes"),
                        Input::new(
                            "staff-status-maintenance-minutes",
                            &self.minutes,
                            full_width,
                        ),
                        cx,
                    )),
            )
            .child(staff_status_field(
                t("staff:statusAdmin.maintenance.reason"),
                Input::new("staff-status-maintenance-reason", &self.reason, full_width),
                cx,
            ))
            .child(
                Button::new(
                    "staff-status-maintenance-start",
                    t("staff:statusAdmin.maintenance.start"),
                    ButtonProps {
                        disabled: !valid_minutes || self.starting,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|card, _event, _window, cx| card.start(cx))),
            )
            .into_any_element()
    }
}

impl Render for StaffMaintenanceCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.maintenance.clone() {
            Some(maintenance) => self.running(&maintenance, cx),
            None => self.start_form(cx),
        };
        settings_card(cx)
            .children(card_heading(
                Some(t("staff:statusAdmin.maintenance.title").into()),
                Some(t("staff:statusAdmin.maintenance.description").into()),
                cx,
            ))
            .child(body)
    }
}
