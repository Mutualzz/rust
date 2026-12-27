use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::status::{
    INCIDENT_MESSAGE_MAX_LENGTH, INCIDENT_STATUSES, Incident, IncidentStatus,
    IncidentUpdateRequest, StatusMonitor,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, InputState, InputStateEvent, Select, SelectProps, Textarea, TextareaProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing};

use super::status_select_options;
use crate::components::staff::spawn_staff_request;
use crate::components::status::incident_card::incident_card;
use crate::components::status::status_page::refresh_status_queries;
use crate::components::toast;

const MESSAGE_ROWS: usize = 2;

pub type DeleteIncidentHandler = std::rc::Rc<dyn Fn(Incident, &mut Window, &mut gpui::App)>;

pub struct StaffIncidentItem {
    rest: RestClient,
    incident: Incident,
    monitors: Vec<StatusMonitor>,
    status: IncidentStatus,
    message: Entity<InputState>,
    updating: bool,
    on_delete: DeleteIncidentHandler,
    _subscription: Subscription,
}

impl StaffIncidentItem {
    pub fn new(
        rest: RestClient,
        incident: Incident,
        on_delete: DeleteIncidentHandler,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(MESSAGE_ROWS, None)
                .with_max_length(INCIDENT_MESSAGE_MAX_LENGTH)
        });
        let subscription = cx.subscribe(&message, |_item, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        Self {
            rest,
            status: incident.status,
            incident,
            monitors: Vec::new(),
            message,
            updating: false,
            on_delete,
            _subscription: subscription,
        }
    }

    pub fn set_data(&mut self, incident: Incident, monitors: Vec<StatusMonitor>) {
        self.incident = incident;
        self.monitors = monitors;
    }

    fn post_update(&mut self, cx: &mut Context<Self>) {
        let body = self.message.read(cx).text().trim().to_owned();
        if body.is_empty() || self.updating {
            return;
        }
        let request = IncidentUpdateRequest {
            status: self.status,
            body,
        };
        let incident_id = self.incident.id;
        self.updating = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_post_incident_update(incident_id, &request).await },
            |item: &mut Self, result, cx| {
                item.updating = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:statusAdmin.incidents.updated"), cx);
                        item.message.update(cx, |input, cx| input.clear_content(cx));
                        refresh_status_queries(cx);
                    }
                    Err(_error) => toast::show_error(t("staff:statusAdmin.errors.generic"), cx),
                }
            },
            cx,
        );
    }

    fn footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_post = !self.message.read(cx).text().trim().is_empty() && !self.updating;
        let item = cx.weak_entity();
        let id = self.incident.id;
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(Textarea::new(
                SharedString::from(format!("staff-status-incident-{id}-message")),
                &self.message,
                TextareaProps::default(),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(theme_spacing(2.0))
                    .child(
                        Select::new(
                            SharedString::from(format!("staff-status-incident-{id}-status")),
                            SelectProps::default(),
                            status_select_options(
                                &INCIDENT_STATUSES,
                                IncidentStatus::as_str,
                                IncidentStatus::label_key,
                            ),
                            Some(SharedString::new_static(self.status.as_str())),
                        )
                        .on_change(move |value, _window, cx| {
                            let Some(status) = IncidentStatus::parse(&value) else {
                                return;
                            };
                            let _ = item.update(cx, |item, cx| {
                                item.status = status;
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("staff-status-incident-{id}-post")),
                            t("staff:statusAdmin.incidents.postUpdate"),
                            ButtonProps {
                                disabled: !can_post,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(|item, _event, _window, cx| item.post_update(cx))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for StaffIncidentItem {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_delete = self.on_delete.clone();
        let delete_incident = self.incident.clone();
        let trailing = Button::new(
            SharedString::from(format!("staff-status-incident-{}-delete", self.incident.id)),
            t("staff:statusAdmin.incidents.delete"),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Plain,
                color: Color::Danger.into(),
                ..crate::components::button::default_props()
            },
        )
        .start_decorator(Icon::new(IconName::Trash))
        .on_click(move |_event, window, cx| on_delete(delete_incident.clone(), window, cx))
        .into_any_element();
        let footer = (!self.incident.is_resolved()).then(|| self.footer(cx));
        incident_card(&self.incident, &self.monitors, Some(trailing), footer, cx)
    }
}
