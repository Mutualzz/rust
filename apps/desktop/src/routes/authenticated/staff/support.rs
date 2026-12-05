use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, SharedString, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryState;
use mutualzz_client::staff::{
    ANY_SUPPORT_FILTER, DEFAULT_SUPPORT_STATUS, SUPPORT_STATUSES, StaffPage, StaffTicketFilter,
    support_filter, support_status_key,
};
use mutualzz_client::support::{
    SUPPORT_CATEGORIES, SupportTicket, TicketPages, merge_ticket_pages, next_support_page_before,
    support_category_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{PaperProps, Select, SelectOption, SelectProps};
use mutualzz_ui_core::{Size, SizeValue};

use super::navigate_staff;
use crate::components::paper::{self, paper};
use crate::components::settings::settings_tabs::settings_tabs;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::support::staff_ticket_pane::StaffTicketPane;
use crate::components::staff::support::staff_tickets_key;
use crate::components::support::ticket_list::{TicketListProps, ticket_list};
use crate::components::support::ticket_placeholder::ticket_placeholder;
use crate::components::support::ticket_row::{TicketRowProps, ticket_row};
use crate::components::support::ticket_split_view::{ticket_divider_color, ticket_split_view};
use crate::components::support::{
    SupportAction, append_ticket_page, ensure_ticket_pages, spawn_ticket_request,
};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const FILTER_GAP: f32 = 10.0;
const FILTER_PADDING_Y: f32 = 10.0;
const FILTER_PADDING_X: f32 = 14.0;

pub struct StaffSupport {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: &'static str,
    category: SharedString,
    ticket_id: Option<String>,
    ticket: Option<Entity<StaffTicketPane>>,
    fetching_next: Option<StaffTicketFilter>,
}

impl StaffSupport {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        ticket_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let support = Self {
            chat,
            rest,
            status: DEFAULT_SUPPORT_STATUS,
            category: SharedString::new_static(ANY_SUPPORT_FILTER),
            ticket_id,
            ticket: None,
            fetching_next: None,
        };
        support.ensure_tickets(cx);
        support
    }

    pub fn set_ticket(&mut self, ticket_id: Option<String>, cx: &mut Context<Self>) {
        let same_ticket = self
            .ticket
            .as_ref()
            .is_some_and(|pane| Some(pane.read(cx).ticket_id()) == ticket_id.as_deref());
        if !same_ticket {
            self.ticket = None;
        }
        self.ticket_id = ticket_id;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn pane(&self) -> Option<Entity<StaffTicketPane>> {
        self.ticket.clone()
    }

    fn filter(&self) -> StaffTicketFilter {
        StaffTicketFilter {
            status: support_filter(self.status),
            category: support_filter(&self.category),
        }
    }

    fn ensure_tickets(&self, cx: &mut Context<Self>) {
        let filter = self.filter();
        let rest = self.rest.clone();
        ensure_ticket_pages(
            &staff_tickets_key(&filter),
            move |before| {
                let rest = rest.clone();
                let filter = filter.clone();
                async move { rest.staff_support_tickets(&filter, before.as_deref()).await }
            },
            cx,
        );
    }

    fn set_status(&mut self, status: &'static str, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_tickets(cx);
        cx.notify();
    }

    fn set_category(&mut self, category: SharedString, cx: &mut Context<Self>) {
        self.category = category;
        self.ensure_tickets(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        let filter = self.filter();
        if self.fetching_next.as_ref() == Some(&filter) {
            return;
        }
        self.fetching_next = Some(filter.clone());
        cx.notify();
        query_client::cancel_refetch(&staff_tickets_key(&filter), cx);
        let requested_before = before.clone();
        let rest = self.rest.clone();
        let request_filter = filter.clone();
        spawn_ticket_request(
            async move {
                rest.staff_support_tickets(&request_filter, Some(&before))
                    .await
            },
            move |result, support, cx| {
                let _ = support.update(cx, |support, _cx| {
                    if support.fetching_next.as_ref() == Some(&filter) {
                        support.fetching_next = None;
                    }
                });
                if let Ok(page) = result {
                    append_ticket_page(&staff_tickets_key(&filter), &requested_before, page, cx);
                }
            },
            cx,
        );
    }

    fn filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let status_support = cx.weak_entity();
        let category_support = cx.weak_entity();
        let tabs = SUPPORT_STATUSES
            .into_iter()
            .map(|status| (status, t(&support_status_key(status)).into()))
            .chain([(ANY_SUPPORT_FILTER, t("staff:support.anyStatus").into())])
            .collect();
        let option = |value: &'static str, label: String| SelectOption {
            value: SharedString::new_static(value),
            label: label.into(),
            variant: None,
            content: None,
        };
        let categories = [option(ANY_SUPPORT_FILTER, t("staff:support.anyCategory"))]
            .into_iter()
            .chain(
                SUPPORT_CATEGORIES
                    .into_iter()
                    .map(|category| option(category, t(&support_category_key(category)))),
            )
            .collect();
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .flex_none()
            .items_center()
            .justify_between()
            .w_full()
            .gap(px(FILTER_GAP))
            .px(px(FILTER_PADDING_X))
            .py(px(FILTER_PADDING_Y))
            .border_b_1()
            .border_color(ticket_divider_color(cx))
            .child(settings_tabs(
                "staff-support-status",
                tabs,
                self.status,
                Rc::new(move |status, _window, cx| {
                    let _ = status_support.update(cx, |support, cx| support.set_status(status, cx));
                }),
                cx,
            ))
            .child(
                Select::new(
                    "staff-support-category",
                    SelectProps {
                        size: SizeValue::Size(Size::Sm),
                        ..SelectProps::default()
                    },
                    categories,
                    Some(self.category.clone()),
                )
                .on_change(move |category, _window, cx| {
                    let _ = category_support
                        .update(cx, |support, cx| support.set_category(category, cx));
                }),
            )
            .into_any_element()
    }

    fn row(&self, ticket: &SupportTicket, cx: &Context<Self>) -> AnyElement {
        let chat = self.chat.clone();
        let ticket_id = ticket.id.clone();
        ticket_row(
            TicketRowProps {
                ticket,
                active: self.ticket_id.as_ref() == Some(&ticket.id),
                status_label: t(&support_status_key(&ticket.status)),
                caption: format!(
                    "@{} · {}",
                    ticket.user.username,
                    t(&support_category_key(&ticket.category))
                ),
                on_click: Rc::new(move |window, cx| {
                    navigate_staff(
                        &chat,
                        StaffPage::SupportTicket(ticket_id.clone()),
                        window,
                        cx,
                    )
                }),
            },
            cx,
        )
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let filter = self.filter();
        let key = staff_tickets_key(&filter);
        let loading = query_client::state(&key, cx).is_loading();
        let pages = query_client::data::<TicketPages>(&key, cx);
        let next_before = pages
            .and_then(|pages| pages.last())
            .and_then(|page| next_support_page_before(page));
        let tickets = pages.map(merge_ticket_pages).unwrap_or_default();
        let rows = tickets.iter().map(|ticket| self.row(ticket, cx)).collect();
        let support = cx.weak_entity();
        let load_more = next_before.map(|before| -> SupportAction {
            Rc::new(move |_window, cx| {
                let _ = support.update(cx, |support, cx| {
                    support.fetch_next_page(before.clone(), cx)
                });
            })
        });
        ticket_list(
            TicketListProps {
                id: "staff-ticket-list",
                leading: None,
                rows,
                loading,
                loading_more: self.fetching_next.as_ref() == Some(&filter),
                loading_label: t("staff:home.loading"),
                empty_label: t("staff:support.empty"),
                load_more_label: t("staff:home.loadMore"),
                on_load_more: load_more,
            },
            cx,
        )
    }
}

impl Render for StaffSupport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if query_client::state(&staff_tickets_key(&self.filter()), cx) == QueryState::default() {
            self.ensure_tickets(cx);
        }
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.support").into(),
                icon: Some(staff_header_icon(IconName::Lifebuoy, Weight::Fill, cx)),
                ..StaffPanelHeaderProps::default()
            },
            window,
            cx,
        );
        let detail = match self.ticket_id.clone() {
            Some(ticket_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.ticket
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffTicketPane::new(chat, rest, ticket_id, window, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            None => ticket_placeholder(t("staff:support.selectTicket"), None, cx),
        };
        let filters = self.filters(cx);
        let list = self.list(cx);
        let split = ticket_split_view(list, detail, self.ticket_id.is_some(), window, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .child(header)
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(2, 0),
                        ..paper::default_props()
                    },
                    cx,
                )
                .border_t_0()
                .border_l_0()
                .border_b_0()
                .flex_col()
                .flex_1()
                .w_full()
                .min_h_0()
                .overflow_hidden()
                .child(filters)
                .child(split),
            )
    }
}
