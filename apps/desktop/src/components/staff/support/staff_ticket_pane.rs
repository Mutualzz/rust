use mutualzz_ui_core::theme_spacing;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Subscription, WeakEntity, Window, div,
    prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryOptions, QueryState};
use mutualzz_client::staff::{StaffPage, StaffTicketUpdate, SupportMessage, SupportTicketDetail};
use mutualzz_i18n::t;
use mutualzz_ui::InputState;

use super::staff_ticket_details::{StaffTicketDetailsProps, staff_ticket_details};
use super::{apply_staff_ticket, staff_ticket_key};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::support::ticket_draft::{clear_ticket_draft, ticket_reply_input};
use crate::components::support::ticket_messages::{
    TicketMessagesProps, TicketScroll, TicketViewer, ticket_messages,
};
use crate::components::support::ticket_pane_header::{TicketPaneHeaderProps, ticket_pane_header};
use crate::components::support::ticket_placeholder::ticket_placeholder;
use crate::components::support::ticket_reply_box::{TicketReplyBoxProps, ticket_reply_box};
use crate::components::support::ticket_split_view::is_ticket_view_compact;
use crate::components::support::{SupportAction, spawn_ticket_request};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::navigate_staff;
use crate::stores::query_client;

const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;
const SKELETON_PADDING: f32 = 5.0;

fn draft_key(ticket_id: &str) -> String {
    format!("staff:{ticket_id}")
}

fn author_name(message: &SupportMessage) -> String {
    let name = message.author.display_name();
    if message.is_staff {
        format!("{name} ({})", t("staff:support.staff"))
    } else {
        name.to_owned()
    }
}

pub struct StaffTicketPane {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    ticket_id: String,
    reply: Entity<InputState>,
    sending: bool,
    updating: bool,
    scroll: TicketScroll,
    _subscription: Subscription,
}

impl StaffTicketPane {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        ticket_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reply, subscription) = ticket_reply_input(
            draft_key(&ticket_id),
            t("staff:support.replyPlaceholder"),
            window,
            cx,
        );
        let pane = Self {
            chat,
            rest,
            ticket_id,
            reply,
            sending: false,
            updating: false,
            scroll: TicketScroll::default(),
            _subscription: subscription,
        };
        pane.ensure_ticket(cx);
        pane
    }

    fn ensure_ticket(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let ticket_id = self.ticket_id.clone();
        query_client::ensure(
            &staff_ticket_key(&self.ticket_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let ticket_id = ticket_id.clone();
                async move { rest.staff_support_ticket(&ticket_id).await }
            },
            cx,
        );
    }

    pub fn ticket_id(&self) -> &str {
        &self.ticket_id
    }

    #[cfg(test)]
    pub fn scroll_handle(&self) -> gpui::ScrollHandle {
        self.scroll.handle.clone()
    }

    fn set_sending(&mut self, sending: bool, cx: &mut Context<Self>) {
        self.sending = sending;
        self.reply
            .update(cx, |input, cx| input.set_read_only(sending, cx));
        cx.notify();
    }

    fn send_reply(&mut self, cx: &mut Context<Self>) {
        let message = self.reply.read(cx).text().trim().to_owned();
        if self.sending || message.is_empty() {
            return;
        }
        self.set_sending(true, cx);
        let ticket_id = self.ticket_id.clone();
        let draft = draft_key(&self.ticket_id);
        let rest = self.rest.clone();
        spawn_ticket_request(
            async move { rest.staff_support_reply(&ticket_id, &message).await },
            move |result, pane, cx| {
                let sent = result.is_ok();
                let _ = pane.update(cx, |pane, cx| {
                    pane.set_sending(false, cx);
                    if sent {
                        pane.reply.update(cx, |input, cx| input.clear_content(cx));
                    }
                });
                match result {
                    Ok(detail) => {
                        clear_ticket_draft(&draft, cx);
                        apply_staff_ticket(detail, cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn update_ticket(&mut self, update: StaffTicketUpdate, cx: &mut Context<Self>) {
        if self.updating {
            return;
        }
        self.updating = true;
        cx.notify();
        let ticket_id = self.ticket_id.clone();
        let rest = self.rest.clone();
        spawn_ticket_request(
            async move { rest.staff_support_update(&ticket_id, &update).await },
            |result, pane, cx| {
                let _ = pane.update(cx, |pane, _cx| pane.updating = false);
                match result {
                    Ok(detail) => apply_staff_ticket(detail, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn back(&self) -> SupportAction {
        let chat = self.chat.clone();
        Rc::new(move |window, cx| navigate_staff(&chat, StaffPage::Support, window, cx))
    }

    fn header(&self, title: String, window: &Window, cx: &Context<Self>) -> AnyElement {
        ticket_pane_header(
            TicketPaneHeaderProps {
                title: title.into(),
                subtitle: None,
                trailing: None,
                on_back: self.back(),
            },
            window,
            cx,
        )
    }

    fn missing(&self, failed: bool, window: &Window, cx: &Context<Self>) -> AnyElement {
        let body = if failed {
            ticket_placeholder(t("staff:support.loadFailed"), None, cx)
        } else {
            div()
                .p(theme_spacing(SKELETON_PADDING))
                .child(list_skeleton(
                    "staff-ticket-skeleton",
                    mutualzz_i18n::t("staff:support.loadingTicket"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        leading: ListRowSkeletonLeading::Avatar,
                        lines: SKELETON_LINES,
                        action: false,
                    },
                    cx,
                ))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.header(t("staff:nav.support"), window, cx))
            .child(body)
            .into_any_element()
    }

    fn conversation(
        &mut self,
        detail: &SupportTicketDetail,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ticket = &detail.ticket;
        self.scroll.follow(detail.messages.len());
        let compact = is_ticket_view_compact(window);
        let update_pane = cx.weak_entity();
        let details = staff_ticket_details(
            StaffTicketDetailsProps {
                ticket,
                account_id: self
                    .chat
                    .upgrade()
                    .and_then(|chat| chat.read(cx).current_user(cx))
                    .map(|user| user.id),
                compact,
                updating: self.updating,
                on_update: Rc::new(move |update, _window, cx| {
                    let _ = update_pane.update(cx, |pane, cx| pane.update_ticket(update, cx));
                }),
            },
            cx,
        );
        let header = self.header(ticket.subject.clone(), window, cx);
        let messages = ticket_messages(
            TicketMessagesProps {
                id: "staff-ticket-messages",
                messages: &detail.messages,
                viewer: TicketViewer::Staff,
                rest: &self.rest,
                scroll: &self.scroll.handle,
            },
            &author_name,
            cx,
        );
        let reply = ticket.is_pending().then(|| {
            let reply_pane = cx.weak_entity();
            ticket_reply_box(
                TicketReplyBoxProps {
                    id: "staff-ticket-reply",
                    input: &self.reply,
                    sending: self.sending,
                    send_label: t("staff:support.sendReply"),
                    sending_label: t("staff:support.sending"),
                    on_send: Rc::new(move |_window, cx| {
                        let _ = reply_pane.update(cx, |pane, cx| pane.send_reply(cx));
                    }),
                },
                cx,
            )
        });
        let root = div().flex().size_full().min_w_0().min_h_0();
        if compact {
            root.flex_col()
                .child(header)
                .child(details)
                .child(messages)
                .children(reply)
                .into_any_element()
        } else {
            root.flex_row()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .min_h_0()
                        .child(header)
                        .child(messages)
                        .children(reply),
                )
                .child(details)
                .into_any_element()
        }
    }
}

impl Render for StaffTicketPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = staff_ticket_key(&self.ticket_id);
        if query_client::state(&key, cx) == QueryState::default() {
            self.ensure_ticket(cx);
        }
        let failed = query_client::state(&key, cx).is_error();
        match query_client::data::<SupportTicketDetail>(&key, cx).cloned() {
            Some(detail) => self.conversation(&detail, window, cx),
            None => self.missing(failed, window, cx),
        }
    }
}
