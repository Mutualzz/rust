mod index;
#[cfg(test)]
mod render_tests;
mod ticket;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::{QueryKey, QueryState};
use mutualzz_client::support::{
    SupportTicket, TicketPages, merge_ticket_pages, next_support_page_before, pending_ticket,
    support_category_key, user_status_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Variant, theme_spacing};

use crate::components::support::new_ticket_form::NewTicketForm;
use crate::components::support::support_layout::{
    SUPPORT_LAYOUT_PADDING, SupportLayoutProps, support_layout,
};
use crate::components::support::ticket_list::{TicketListProps, ticket_list};
use crate::components::support::ticket_pane_header::{TicketPaneHeaderProps, ticket_pane_header};
use crate::components::support::ticket_placeholder::ticket_placeholder;
use crate::components::support::ticket_row::{TicketRowProps, ticket_row};
use crate::components::support::ticket_split_view::{
    TICKET_LIST_WIDTH, is_ticket_view_narrow, ticket_divider_color, ticket_split_view,
};
use crate::components::support::{
    SupportAction, append_ticket_page, ensure_ticket_pages, spawn_ticket_request,
};
use crate::routes::authenticated::ChatView;
use crate::stores::navigation_store::NavigationStore;
use crate::stores::query_client;
use ticket::SupportTicketPane;

pub(crate) const TICKETS_QUERY: &str = "support-tickets";
const TICKETS_MAX_WIDTH: f32 = 1120.0;
const NEW_BAR_HEIGHT: f32 = 64.0;
const NEW_BAR_PADDING_Y: f32 = 2.5;
const NEW_BAR_PADDING_X: f32 = 3.5;

pub(crate) fn tickets_key() -> QueryKey {
    QueryKey::new([TICKETS_QUERY])
}

pub(crate) fn ticket_key(ticket_id: &str) -> QueryKey {
    QueryKey::new(["support-ticket", ticket_id])
}

fn navigate_support(
    chat: &WeakEntity<ChatView>,
    route: AppRoute,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
}

fn navigate_action(chat: &WeakEntity<ChatView>, route: AppRoute) -> SupportAction {
    let chat = chat.clone();
    Rc::new(move |window, cx| navigate_support(&chat, route.clone(), window, cx))
}

fn exit_action(chat: &WeakEntity<ChatView>) -> SupportAction {
    let chat = chat.clone();
    Rc::new(move |window, cx| {
        let _ = chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
    })
}

fn user_ticket_row(
    ticket: &SupportTicket,
    active: bool,
    chat: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    ticket_row(
        TicketRowProps {
            ticket,
            active,
            status_label: t(&user_status_key(&ticket.status)),
            caption: t(&support_category_key(&ticket.category)),
            on_click: navigate_action(chat, AppRoute::SupportTicket(ticket.id.clone())),
        },
        cx,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupportRoute {
    Home,
    Tickets,
    New,
    Ticket(String),
}

impl SupportRoute {
    pub fn from_app_route(route: &AppRoute) -> Option<Self> {
        match route {
            AppRoute::Support => Some(Self::Home),
            AppRoute::SupportTickets => Some(Self::Tickets),
            AppRoute::SupportNewTicket => Some(Self::New),
            AppRoute::SupportTicket(ticket_id) => Some(Self::Ticket(ticket_id.clone())),
            _ => None,
        }
    }

    fn is_tickets_layout(&self) -> bool {
        *self != Self::Home
    }

    fn observes_list(&self, previous: &Self) -> bool {
        match self {
            Self::Home => *previous != Self::Home,
            Self::Tickets | Self::New => previous != self,
            Self::Ticket(_) => !previous.is_tickets_layout(),
        }
    }
}

fn tickets_redirect(tickets: &[SupportTicket], loaded: bool) -> Option<AppRoute> {
    match tickets.first() {
        Some(ticket) => Some(AppRoute::SupportTicket(ticket.id.clone())),
        None if loaded => Some(AppRoute::SupportNewTicket),
        None => None,
    }
}

pub struct SupportPanel {
    route: SupportRoute,
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    ticket: Option<Entity<SupportTicketPane>>,
    form: Option<Entity<NewTicketForm>>,
    fetching_next: bool,
}

impl SupportPanel {
    pub fn new(
        route: SupportRoute,
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        let panel = Self {
            route,
            chat,
            rest,
            ticket: None,
            form: None,
            fetching_next: false,
        };
        panel.ensure_tickets(cx);
        panel
    }

    pub fn set_route(&mut self, route: SupportRoute, cx: &mut Context<Self>) {
        if route.observes_list(&self.route) {
            self.ensure_tickets(cx);
            query_client::refetch(&tickets_key(), cx);
        }
        let same_ticket = matches!(
            (&route, &self.ticket),
            (SupportRoute::Ticket(ticket_id), Some(pane)) if pane.read(cx).ticket_id() == ticket_id
        );
        if !same_ticket {
            self.ticket = None;
        }
        if route != SupportRoute::New {
            self.form = None;
        }
        self.route = route;
        cx.notify();
    }

    fn ensure_tickets(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        ensure_ticket_pages(
            &tickets_key(),
            move |before| {
                let rest = rest.clone();
                async move { rest.support_tickets(before.as_deref()).await }
            },
            cx,
        );
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        query_client::cancel_refetch(&tickets_key(), cx);
        let requested_before = before.clone();
        let rest = self.rest.clone();
        spawn_ticket_request(
            async move { rest.support_tickets(Some(&before)).await },
            move |result, panel, cx| {
                let _ = panel.update(cx, |panel, _cx| panel.fetching_next = false);
                if let Ok(page) = result {
                    append_ticket_page(&tickets_key(), &requested_before, page, cx);
                }
            },
            cx,
        );
    }

    fn redirect(&self, route: AppRoute, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.weak_entity();
        let chat = self.chat.clone();
        window.defer(cx, move |window, cx| {
            let still_listing = panel
                .read_with(cx, |panel, _cx| panel.route == SupportRoute::Tickets)
                .unwrap_or(false);
            if !still_listing {
                return;
            }
            cx.update_global::<NavigationStore, _>(|store, _cx| store.replace_next_record());
            navigate_support(&chat, route, window, cx);
        });
    }

    fn new_ticket_pane(
        &mut self,
        tickets: &[SupportTicket],
        loading: bool,
        pane_width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let header = ticket_pane_header(
            TicketPaneHeaderProps {
                title: t("common:support.newTicket").into(),
                subtitle: None,
                trailing: None,
                on_back: navigate_action(&self.chat, AppRoute::SupportTickets),
            },
            window,
            cx,
        );
        let body = if let Some(pending) = pending_ticket(tickets) {
            self.form = None;
            let open = navigate_action(&self.chat, AppRoute::SupportTicket(pending.id.clone()));
            let view = Button::new(
                "support-view-pending",
                t("common:support.viewTicket"),
                ButtonProps::default(),
            )
            .on_click(move |_event, window, cx| open(window, cx));
            Some(ticket_placeholder(
                t("common:support.pendingTicketExists"),
                Some(view.into_any_element()),
                cx,
            ))
        } else if loading {
            None
        } else {
            let form = self
                .form
                .get_or_insert_with(|| {
                    let rest = self.rest.clone();
                    let chat = self.chat.clone();
                    cx.new(|cx| {
                        NewTicketForm::new(
                            rest,
                            pane_width,
                            Rc::new(move |ticket_id, window, cx| {
                                navigate_support(
                                    &chat,
                                    AppRoute::SupportTicket(ticket_id),
                                    window,
                                    cx,
                                )
                            }),
                            cx,
                        )
                    })
                })
                .clone();
            form.update(cx, |form, _cx| form.set_width(pane_width));
            Some(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .child(form)
                    .into_any_element(),
            )
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(header)
            .children(body)
            .into_any_element()
    }

    fn list_column(
        &self,
        tickets: &[SupportTicket],
        loading: bool,
        next_before: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let creating = self.route == SupportRoute::New;
        let active_id = match &self.route {
            SupportRoute::Ticket(ticket_id) => Some(ticket_id.as_str()),
            _ => None,
        };
        let rows = tickets
            .iter()
            .map(|ticket| {
                user_ticket_row(
                    ticket,
                    active_id == Some(ticket.id.as_str()),
                    &self.chat,
                    cx,
                )
            })
            .collect();
        let new_ticket = navigate_action(&self.chat, AppRoute::SupportNewTicket);
        let panel = cx.weak_entity();
        let load_more = next_before.map(|before| -> SupportAction {
            Rc::new(move |_window, cx| {
                let _ = panel.update(cx, |panel, cx| panel.fetch_next_page(before.clone(), cx));
            })
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .w_full()
                    .min_h(px(NEW_BAR_HEIGHT))
                    .px(theme_spacing(NEW_BAR_PADDING_X))
                    .py(theme_spacing(NEW_BAR_PADDING_Y))
                    .border_b_1()
                    .border_color(ticket_divider_color(cx))
                    .child(
                        Button::new(
                            "support-new-ticket",
                            t("common:support.newTicket"),
                            ButtonProps {
                                variant: Variant::Soft,
                                color: if creating {
                                    Color::Primary.into()
                                } else {
                                    Color::Neutral.into()
                                },
                                full_width: true,
                                ..ButtonProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
                        .on_click(move |_event, window, cx| new_ticket(window, cx)),
                    ),
            )
            .child(ticket_list(
                TicketListProps {
                    id: "support-ticket-list",
                    leading: None,
                    rows,
                    loading,
                    loading_more: self.fetching_next,
                    loading_label: t("common:support.loadingTickets"),
                    empty_label: t("common:support.noTickets"),
                    load_more_label: t("common:support.loadMore"),
                    on_load_more: load_more,
                },
                cx,
            ))
            .into_any_element()
    }

    fn tickets_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let key = tickets_key();
        let loading = query_client::state(&key, cx).is_loading();
        let pages = query_client::data::<TicketPages>(&key, cx);
        let loaded = pages.is_some();
        let next_before = pages
            .and_then(|pages| pages.last())
            .and_then(|page| next_support_page_before(page));
        let tickets = pages.map(merge_ticket_pages).unwrap_or_default();
        let narrow = is_ticket_view_narrow(window);
        if self.route == SupportRoute::Tickets
            && !narrow
            && let Some(route) = tickets_redirect(&tickets, loaded)
        {
            self.redirect(route, window, cx);
        }
        let layout_width = (f32::from(window.viewport_size().width)
            - f32::from(theme_spacing(SUPPORT_LAYOUT_PADDING)) * 2.0)
            .min(TICKETS_MAX_WIDTH);
        let pane_width = if narrow {
            layout_width
        } else {
            layout_width - TICKET_LIST_WIDTH
        };
        let detail = match self.route.clone() {
            SupportRoute::New => self.new_ticket_pane(&tickets, loading, pane_width, window, cx),
            SupportRoute::Ticket(ticket_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.ticket
                    .get_or_insert_with(|| {
                        cx.new(|cx| SupportTicketPane::new(chat, rest, ticket_id, window, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            SupportRoute::Home | SupportRoute::Tickets => {
                ticket_placeholder(t("common:support.selectTicket"), None, cx)
            }
        };
        let list = self.list_column(&tickets, loading, next_before, cx);
        let show_detail = matches!(self.route, SupportRoute::New | SupportRoute::Ticket(_));
        let split = ticket_split_view(list, detail, show_detail, window, cx);
        support_layout(
            SupportLayoutProps {
                title: t("common:support.myTickets").into(),
                max_width: TICKETS_MAX_WIDTH,
                on_back: Some(navigate_action(&self.chat, AppRoute::Support)),
                on_exit: exit_action(&self.chat),
            },
            split,
            cx,
        )
    }
}

impl Render for SupportPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if query_client::state(&tickets_key(), cx) == QueryState::default() {
            self.ensure_tickets(cx);
        }
        if self.route.is_tickets_layout() {
            self.tickets_layout(window, cx)
        } else {
            index::support_home(&self.chat, window, cx)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(id: &str) -> SupportTicket {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "category": "bug",
            "subject": "Crash",
            "status": "open",
            "user": { "id": "2", "username": "bob" },
        }))
        .expect("ticket")
    }

    #[test]
    fn the_list_page_opens_the_first_ticket_or_the_form() {
        assert_eq!(
            tickets_redirect(&[ticket("7"), ticket("6")], true),
            Some(AppRoute::SupportTicket("7".to_owned()))
        );
        assert_eq!(
            tickets_redirect(&[], true),
            Some(AppRoute::SupportNewTicket)
        );
        assert_eq!(tickets_redirect(&[], false), None);
    }

    #[test]
    fn the_list_is_checked_again_when_a_page_that_reads_it_opens() {
        let ticket = SupportRoute::Ticket("7".to_owned());
        assert!(SupportRoute::Tickets.observes_list(&SupportRoute::Home));
        assert!(SupportRoute::New.observes_list(&ticket));
        assert!(SupportRoute::Home.observes_list(&ticket));
        assert!(ticket.observes_list(&SupportRoute::Home));
        assert!(!ticket.observes_list(&SupportRoute::New));
        assert!(!SupportRoute::New.observes_list(&SupportRoute::New));
    }
}
