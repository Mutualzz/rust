mod index;
mod ticket;
mod tickets;

use gpui::{App, Context, Entity, IntoElement, Render, WeakEntity, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::QueryKey;

use crate::routes::authenticated::ChatView;
use ticket::SupportTicketPage;
use tickets::SupportTicketsPage;

pub(crate) const MAX_CONTENT_WIDTH: f32 = 640.0;
pub(crate) const CARD_RADIUS: f32 = 12.0;
pub(crate) const MESSAGE_DATE_FORMAT: &str = "MMM D, h:mm A";

pub(crate) fn tickets_key() -> QueryKey {
    QueryKey::new(["support-tickets"])
}

pub(crate) fn ticket_key(ticket_id: &str) -> QueryKey {
    QueryKey::new(["support-ticket", ticket_id])
}

pub(crate) fn navigate_support(
    chat: &WeakEntity<ChatView>,
    route: AppRoute,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
}

pub(crate) fn exit_support(chat: &WeakEntity<ChatView>, window: &mut Window, cx: &mut App) {
    let _ = chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupportRoute {
    Home,
    Tickets { new: bool },
    Ticket(String),
}

impl SupportRoute {
    pub fn from_app_route(route: &AppRoute) -> Option<Self> {
        match route {
            AppRoute::Support => Some(Self::Home),
            AppRoute::SupportTickets { new } => Some(Self::Tickets { new: *new }),
            AppRoute::SupportTicket(ticket_id) => Some(Self::Ticket(ticket_id.clone())),
            _ => None,
        }
    }
}

pub struct SupportPanel {
    route: SupportRoute,
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    tickets: Option<Entity<SupportTicketsPage>>,
    ticket: Option<Entity<SupportTicketPage>>,
}

impl SupportPanel {
    pub fn new(route: SupportRoute, chat: WeakEntity<ChatView>, rest: RestClient) -> Self {
        Self {
            route,
            chat,
            rest,
            tickets: None,
            ticket: None,
        }
    }

    pub fn set_route(&mut self, route: SupportRoute, cx: &mut Context<Self>) {
        match &route {
            SupportRoute::Tickets { new } => {
                if let Some(tickets) = &self.tickets {
                    let requested_new = *new;
                    tickets.update(cx, |tickets, cx| {
                        tickets.set_requested_new(requested_new, cx)
                    });
                }
            }
            _ => self.tickets = None,
        }
        let same_ticket = matches!(
            (&route, &self.ticket),
            (SupportRoute::Ticket(ticket_id), Some(page)) if page.read(cx).ticket_id() == ticket_id
        );
        if !same_ticket {
            self.ticket = None;
        }
        self.route = route;
        cx.notify();
    }
}

impl Render for SupportPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.route.clone() {
            SupportRoute::Home => index::support_home(self.chat.clone(), window, cx),
            SupportRoute::Tickets { new } => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.tickets
                    .get_or_insert_with(|| {
                        cx.new(|cx| SupportTicketsPage::new(chat, rest, new, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            SupportRoute::Ticket(ticket_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.ticket
                    .get_or_insert_with(|| {
                        cx.new(|cx| SupportTicketPage::new(chat, rest, ticket_id, cx))
                    })
                    .clone()
                    .into_any_element()
            }
        }
    }
}
