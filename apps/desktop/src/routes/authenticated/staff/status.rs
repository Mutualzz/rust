use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, Task, WeakEntity, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::status::{
    DEFAULT_RECENT_INCIDENT_DAYS, Incident, IncidentsResponse, StatusResponse, incidents_query_key,
    status_query_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{
    Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::muted_text;
use crate::components::staff::spawn_staff_request;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::status::staff_incident_composer::StaffIncidentComposer;
use crate::components::staff::status::staff_incident_item::{
    DeleteIncidentHandler, StaffIncidentItem,
};
use crate::components::staff::status::staff_maintenance_card::StaffMaintenanceCard;
use crate::components::status::status_page::{
    ensure_status_queries, refresh_status_queries, status_refresh_task,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::staff_scroll_paper;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const SKELETON_COUNT: usize = 4;

pub struct StaffStatus {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    maintenance_card: Entity<StaffMaintenanceCard>,
    composer: Entity<StaffIncidentComposer>,
    items: HashMap<String, Entity<StaffIncidentItem>>,
    confirm_delete: Option<Incident>,
    deleting: bool,
    _refresh: Task<()>,
}

impl StaffStatus {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_status_queries(cx);
        let card_rest = rest.clone();
        let composer_rest = rest.clone();
        Self {
            chat,
            rest,
            maintenance_card: cx.new(|cx| StaffMaintenanceCard::new(card_rest, window, cx)),
            composer: cx.new(|cx| StaffIncidentComposer::new(composer_rest, cx)),
            items: HashMap::new(),
            confirm_delete: None,
            deleting: false,
            _refresh: status_refresh_task(cx),
        }
    }

    fn delete_handler(&self, cx: &Context<Self>) -> DeleteIncidentHandler {
        let page = cx.weak_entity();
        Rc::new(move |incident, _window, cx| {
            let _ = page.update(cx, |page, cx| {
                page.confirm_delete = Some(incident);
                cx.notify();
            });
        })
    }

    fn delete(&mut self, incident_id: i64, cx: &mut Context<Self>) {
        if self.deleting {
            return;
        }
        self.deleting = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_delete_incident(incident_id).await },
            |page: &mut Self, result, cx| {
                page.deleting = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:statusAdmin.incidents.deleted"), cx);
                        page.confirm_delete = None;
                        refresh_status_queries(cx);
                    }
                    Err(_error) => toast::show_error(t("staff:statusAdmin.errors.generic"), cx),
                }
            },
            cx,
        );
    }

    fn item(
        &mut self,
        key: String,
        incident: &Incident,
        monitors: &[mutualzz_client::status::StatusMonitor],
        cx: &mut Context<Self>,
    ) -> Entity<StaffIncidentItem> {
        let on_delete = self.delete_handler(cx);
        let rest = self.rest.clone();
        let item = self
            .items
            .entry(key)
            .or_insert_with(|| {
                let incident = incident.clone();
                cx.new(|cx| StaffIncidentItem::new(rest, incident, on_delete, cx))
            })
            .clone();
        let incident = incident.clone();
        let monitors = monitors.to_vec();
        item.update(cx, |item, _cx| item.set_data(incident, monitors));
        item
    }

    fn section_label(text: String, cx: &App) -> AnyElement {
        div()
            .typography(TypographyLevel::BodySm)
            .font_weight(FontWeight::BOLD)
            .text_color(cx.theme().typography.colors.muted)
            .child(text)
            .into_any_element()
    }

    fn body(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = query_client::state(&status_query_key(), cx);
        let Some(status) = query_client::data::<StatusResponse>(&status_query_key(), cx).cloned()
        else {
            self.items.clear();
            if state.error.is_none() {
                return vec![
                    list_skeleton(
                        "staff-status-skeleton",
                        mutualzz_i18n::t("staff:home.loading"),
                        SKELETON_COUNT,
                        ListRowSkeletonProps::default(),
                        cx,
                    )
                    .into_any_element(),
                ];
            }
            return vec![muted_text(t("staff:statusAdmin.errors.load"), cx).into_any_element()];
        };
        let incidents =
            query_client::data::<IncidentsResponse>(&incidents_query_key(), cx).cloned();
        let monitors = status.all_monitors();
        let all_incidents = incidents
            .as_ref()
            .map(|response| response.incidents.clone())
            .unwrap_or_default();
        let (resolved, ongoing): (Vec<Incident>, Vec<Incident>) =
            all_incidents.into_iter().partition(Incident::is_resolved);

        let maintenance = status.maintenance.clone();
        self.maintenance_card
            .update(cx, |card, _cx| card.set_maintenance(maintenance));
        let composer_monitors = monitors.clone();
        self.composer
            .update(cx, |composer, _cx| composer.set_monitors(composer_monitors));

        let mut children = vec![
            self.maintenance_card.clone().into_any_element(),
            self.composer.clone().into_any_element(),
            Self::section_label(t("staff:statusAdmin.incidents.ongoing"), cx),
        ];
        let mut live_keys = Vec::new();
        if ongoing.is_empty() {
            children.push(muted_text(t("staff:statusAdmin.incidents.none"), cx).into_any_element());
        }
        for incident in &ongoing {
            let key = format!("{}-{}", incident.id, incident.status.as_str());
            live_keys.push(key.clone());
            children.push(self.item(key, incident, &monitors, cx).into_any_element());
        }
        if !resolved.is_empty() {
            let days = incidents
                .as_ref()
                .map_or(DEFAULT_RECENT_INCIDENT_DAYS, |response| response.days);
            children.push(Self::section_label(
                t_args(
                    "staff:statusAdmin.incidents.recent",
                    &[("days", &days.to_string())],
                ),
                cx,
            ));
            for incident in &resolved {
                let key = incident.id.to_string();
                live_keys.push(key.clone());
                children.push(self.item(key, incident, &monitors, cx).into_any_element());
            }
        }
        self.items.retain(|key, _item| live_keys.contains(key));
        children
    }

    fn delete_confirm(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let incident = self.confirm_delete.as_ref()?;
        let close_page = cx.weak_entity();
        let confirm_page = cx.weak_entity();
        let incident_id = incident.id;
        let title = t("staff:statusAdmin.incidents.deleteTitle");
        Some(
            confirm_dialog(
                ConfirmDialogProps {
                    id: "staff-status-incident-delete-confirm",
                    title: title.clone().into(),
                    body: t_args(
                        "staff:statusAdmin.incidents.deleteConfirm",
                        &[("title", &incident.title)],
                    )
                    .into(),
                    confirm_label: title.into(),
                    cancel_label: t("common:cancel").into(),
                    pending: self.deleting,
                    body_opacity: 1.0,
                    confirm_color: mutualzz_ui_core::Color::Danger,
                    confirm_loading: true,
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close_page.update(cx, |page, cx| {
                            if !page.deleting {
                                page.confirm_delete = None;
                                cx.notify();
                            }
                        });
                    }),
                    on_confirm: Rc::new(move |_window, cx| {
                        let _ = confirm_page.update(cx, |page, cx| page.delete(incident_id, cx));
                    }),
                },
                window,
                cx,
            )
            .into_any_element(),
        )
    }
}

impl Render for StaffStatus {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let chat = self.chat.clone();
        let open_page = Button::new(
            "staff-status-open-page",
            t("staff:statusAdmin.openPage"),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Soft,
                ..crate::components::button::default_props()
            },
        )
        .start_decorator(Icon::new(IconName::ArrowSquareOut))
        .on_click(move |_event, window, cx| {
            let _ = chat.update(cx, |chat, cx| chat.navigate(AppRoute::Status, window, cx));
        })
        .into_any_element();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.status").into(),
                icon: Some(staff_header_icon(IconName::Heartbeat, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: Some(open_page),
            },
            window,
            cx,
        );
        let body = self.body(cx);
        let confirm = self.delete_confirm(window, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-status-scroll", breakpoint, true, cx)
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w_full()
                            .max_w(px(CONTENT_MAX_WIDTH))
                            .gap(theme_spacing(3.0))
                            .children(body),
                    ),
            )
            .children(confirm)
    }
}
