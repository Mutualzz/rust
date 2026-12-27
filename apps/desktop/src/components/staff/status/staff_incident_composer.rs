use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::status::{
    INCIDENT_IMPACTS, INCIDENT_MESSAGE_MAX_LENGTH, INCIDENT_TITLE_MAX_LENGTH, IncidentImpact,
    IncidentRequest, IncidentStatus, OPEN_INCIDENT_STATUSES, StatusMonitor, monitor_name_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, Checkbox, CheckboxProps, Input, InputProps, InputState, InputStateEvent,
    Select, SelectProps, Textarea, TextareaProps,
};
use mutualzz_ui_core::theme_spacing;

use super::{staff_status_field, status_select_options};
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::staff::spawn_staff_request;
use crate::components::status::status_page::refresh_status_queries;
use crate::components::toast;

const MESSAGE_ROWS: usize = 4;

pub struct StaffIncidentComposer {
    rest: RestClient,
    monitors: Vec<StatusMonitor>,
    title: Entity<InputState>,
    message: Entity<InputState>,
    impact: IncidentImpact,
    status: IncidentStatus,
    monitor_ids: Vec<String>,
    posting: bool,
    _subscriptions: Vec<Subscription>,
}

impl StaffIncidentComposer {
    pub fn new(rest: RestClient, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(cx).with_max_length(INCIDENT_TITLE_MAX_LENGTH));
        let message = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(MESSAGE_ROWS, None)
                .with_max_length(INCIDENT_MESSAGE_MAX_LENGTH)
        });
        let subscriptions = [&title, &message]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_composer, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        Self {
            rest,
            monitors: Vec::new(),
            title,
            message,
            impact: IncidentImpact::Minor,
            status: IncidentStatus::Investigating,
            monitor_ids: Vec::new(),
            posting: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_monitors(&mut self, monitors: Vec<StatusMonitor>) {
        self.monitors = monitors;
    }

    fn trimmed(input: &Entity<InputState>, cx: &Context<Self>) -> String {
        input.read(cx).text().trim().to_owned()
    }

    fn can_post(&self, cx: &Context<Self>) -> bool {
        !Self::trimmed(&self.title, cx).is_empty() && !Self::trimmed(&self.message, cx).is_empty()
    }

    fn toggle_monitor(&mut self, monitor_id: &str, cx: &mut Context<Self>) {
        match self.monitor_ids.iter().position(|id| id == monitor_id) {
            Some(index) => {
                self.monitor_ids.remove(index);
            }
            None => self.monitor_ids.push(monitor_id.to_owned()),
        }
        cx.notify();
    }

    fn post(&mut self, cx: &mut Context<Self>) {
        if !self.can_post(cx) || self.posting {
            return;
        }
        let request = IncidentRequest {
            title: Self::trimmed(&self.title, cx),
            impact: self.impact,
            status: self.status,
            body: Self::trimmed(&self.message, cx),
            monitor_ids: self.monitor_ids.clone(),
        };
        self.posting = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_post_incident(&request).await },
            |composer: &mut Self, result, cx| {
                composer.posting = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:statusAdmin.incidents.posted"), cx);
                        composer
                            .title
                            .update(cx, |input, cx| input.clear_content(cx));
                        composer
                            .message
                            .update(cx, |input, cx| input.clear_content(cx));
                        composer.monitor_ids.clear();
                        composer.impact = IncidentImpact::Minor;
                        composer.status = IncidentStatus::Investigating;
                        refresh_status_queries(cx);
                    }
                    Err(_error) => toast::show_error(t("staff:statusAdmin.errors.generic"), cx),
                }
            },
            cx,
        );
    }

    fn selects(&self, cx: &mut Context<Self>) -> AnyElement {
        let impact_composer = cx.weak_entity();
        let status_composer = cx.weak_entity();
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(2.0))
            .child(staff_status_field(
                t("staff:statusAdmin.incidents.impact"),
                Select::new(
                    "staff-status-incident-impact",
                    SelectProps::default(),
                    status_select_options(
                        &INCIDENT_IMPACTS,
                        IncidentImpact::as_str,
                        IncidentImpact::label_key,
                    ),
                    Some(SharedString::new_static(self.impact.as_str())),
                )
                .on_change(move |value, _window, cx| {
                    let Some(impact) = IncidentImpact::parse(&value) else {
                        return;
                    };
                    let _ = impact_composer.update(cx, |composer, cx| {
                        composer.impact = impact;
                        cx.notify();
                    });
                }),
                cx,
            ))
            .child(staff_status_field(
                t("staff:statusAdmin.incidents.status"),
                Select::new(
                    "staff-status-incident-status",
                    SelectProps::default(),
                    status_select_options(
                        &OPEN_INCIDENT_STATUSES,
                        IncidentStatus::as_str,
                        IncidentStatus::label_key,
                    ),
                    Some(SharedString::new_static(self.status.as_str())),
                )
                .on_change(move |value, _window, cx| {
                    let Some(status) = IncidentStatus::parse(&value) else {
                        return;
                    };
                    let _ = status_composer.update(cx, |composer, cx| {
                        composer.status = status;
                        cx.notify();
                    });
                }),
                cx,
            ))
            .into_any_element()
    }

    fn affected(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.monitors.is_empty() {
            return None;
        }
        let checkboxes = self
            .monitors
            .iter()
            .map(|monitor| {
                let label = monitor_name_key(&monitor.id).map_or_else(|| monitor.name.clone(), t);
                let monitor_id = monitor.id.clone();
                let composer = cx.weak_entity();
                Checkbox::new(
                    SharedString::from(format!("staff-status-affected-{}", monitor.id)),
                    CheckboxProps {
                        checked: self.monitor_ids.contains(&monitor.id),
                        ..CheckboxProps::default()
                    },
                )
                .label(label)
                .on_change(move |_checked, _window, cx| {
                    let _ = composer
                        .update(cx, |composer, cx| composer.toggle_monitor(&monitor_id, cx));
                })
            })
            .collect::<Vec<_>>();
        Some(staff_status_field(
            t("staff:statusAdmin.incidents.affected"),
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(2.0))
                .children(checkboxes),
            cx,
        ))
    }
}

impl Render for StaffIncidentComposer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_post = self.can_post(cx) && !self.posting;
        let selects = self.selects(cx);
        let affected = self.affected(cx);
        settings_card(cx)
            .children(card_heading(
                Some(t("staff:statusAdmin.incidents.new").into()),
                Some(t("staff:statusAdmin.incidents.newDescription").into()),
                cx,
            ))
            .child(staff_status_field(
                t("staff:statusAdmin.incidents.title"),
                Input::new(
                    "staff-status-incident-title",
                    &self.title,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                ),
                cx,
            ))
            .child(selects)
            .child(staff_status_field(
                t("staff:statusAdmin.incidents.message"),
                Textarea::new(
                    "staff-status-incident-message",
                    &self.message,
                    TextareaProps::default(),
                ),
                cx,
            ))
            .children(affected)
            .child(
                div().flex().flex_row().justify_end().child(
                    Button::new(
                        "staff-status-incident-post",
                        t("staff:statusAdmin.incidents.post"),
                        ButtonProps {
                            disabled: !can_post,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(cx.listener(|composer, _event, _window, cx| composer.post(cx))),
                ),
            )
    }
}
