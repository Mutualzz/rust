use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Subscription, WeakEntity, Window, div,
    prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::{QueryOptions, QueryState};
use mutualzz_client::staff::format_staff_date;
use mutualzz_client::support::{
    SupportMessage, SupportTicketDetail, support_category_key, user_status_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputState, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, Variant, theme_spacing};

use super::{TICKETS_QUERY, navigate_action, ticket_key};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::support::spawn_ticket_request;
use crate::components::support::ticket_draft::{clear_ticket_draft, ticket_reply_input};
use crate::components::support::ticket_messages::{
    TicketMessagesProps, TicketScroll, TicketViewer, ticket_messages,
};
use crate::components::support::ticket_pane_header::{TicketPaneHeaderProps, ticket_pane_header};
use crate::components::support::ticket_placeholder::ticket_placeholder;
use crate::components::support::ticket_reply_box::{TicketReplyBoxProps, ticket_reply_box};
use crate::components::support::ticket_split_view::ticket_divider_color;
use crate::components::support::ticket_status_chip::ticket_status_chip;
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const OPENED_DATE_FORMAT: &str = "MMM D, YYYY";
const SKELETON_COUNT: usize = 3;
const SKELETON_LINES: usize = 3;
const SKELETON_PADDING: f32 = 5.0;
const CLOSED_GAP: f32 = 3.0;
const CLOSED_PADDING: f32 = 3.5;

fn draft_key(ticket_id: &str) -> String {
    format!("user:{ticket_id}")
}

fn author_name(message: &SupportMessage) -> String {
    if message.is_staff {
        t("common:support.staffLabel")
    } else {
        message.author.display_name().to_owned()
    }
}

pub struct SupportTicketPane {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    ticket_id: String,
    reply: Entity<InputState>,
    sending: bool,
    scroll: TicketScroll,
    _subscription: Subscription,
}

impl SupportTicketPane {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        ticket_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reply, subscription) = ticket_reply_input(
            draft_key(&ticket_id),
            t("common:support.writeReply"),
            window,
            cx,
        );
        let pane = Self {
            chat,
            rest,
            ticket_id,
            reply,
            sending: false,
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
            &ticket_key(&self.ticket_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let ticket_id = ticket_id.clone();
                async move { rest.support_ticket(&ticket_id).await }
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
        let request_ticket_id = ticket_id.clone();
        let rest = self.rest.clone();
        spawn_ticket_request(
            async move {
                rest.reply_support_ticket(&request_ticket_id, &message)
                    .await
            },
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
                        clear_ticket_draft(&draft_key(&ticket_id), cx);
                        query_client::set_data(
                            &ticket_key(&ticket_id),
                            detail,
                            QueryOptions::default(),
                            cx,
                        );
                        query_client::invalidate(&[TICKETS_QUERY], cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn closed_notice(&self, cx: &Context<Self>) -> AnyElement {
        let new_ticket = navigate_action(&self.chat, AppRoute::SupportNewTicket);
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .flex_none()
            .items_center()
            .justify_between()
            .w_full()
            .gap(theme_spacing(CLOSED_GAP))
            .p(theme_spacing(CLOSED_PADDING))
            .border_t_1()
            .border_color(ticket_divider_color(cx))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t("common:support.ticketClosedHint")),
            )
            .child(
                Button::new(
                    "support-ticket-new",
                    t("common:support.newTicket"),
                    ButtonProps {
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| new_ticket(window, cx)),
            )
            .into_any_element()
    }

    fn missing(&self, failed: bool, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let header = ticket_pane_header(
            TicketPaneHeaderProps {
                title: t("common:support.myTickets").into(),
                subtitle: None,
                trailing: None,
                on_back: navigate_action(&self.chat, AppRoute::SupportTickets),
            },
            window,
            cx,
        );
        let body = if failed {
            ticket_placeholder(t("common:support.ticketLoadFailed"), None, cx)
        } else {
            div()
                .p(theme_spacing(SKELETON_PADDING))
                .child(list_skeleton(
                    "support-ticket-skeleton",
                    mutualzz_i18n::t("common:support.loading"),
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
        vec![header, body]
    }

    fn conversation(
        &mut self,
        detail: &SupportTicketDetail,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let ticket = &detail.ticket;
        self.scroll.follow(detail.messages.len());
        let opened = t_args(
            "common:support.openedAt",
            &[(
                "date",
                &format_staff_date(&ticket.created_at, OPENED_DATE_FORMAT),
            )],
        );
        let header = ticket_pane_header(
            TicketPaneHeaderProps {
                title: ticket.subject.clone().into(),
                subtitle: Some(
                    format!("{} · {opened}", t(&support_category_key(&ticket.category))).into(),
                ),
                trailing: Some(ticket_status_chip(
                    &ticket.status,
                    t(&user_status_key(&ticket.status)),
                    cx,
                )),
                on_back: navigate_action(&self.chat, AppRoute::SupportTickets),
            },
            window,
            cx,
        );
        let messages = ticket_messages(
            TicketMessagesProps {
                id: "support-ticket-messages",
                messages: &detail.messages,
                viewer: TicketViewer::User,
                rest: &self.rest,
                scroll: &self.scroll.handle,
            },
            &author_name,
            cx,
        );
        let footer = if ticket.is_pending() {
            let pane = cx.weak_entity();
            ticket_reply_box(
                TicketReplyBoxProps {
                    id: "support-ticket-reply",
                    input: &self.reply,
                    sending: self.sending,
                    send_label: t("common:support.sendReply"),
                    sending_label: t("settings:account.sending"),
                    on_send: Rc::new(move |_window, cx| {
                        let _ = pane.update(cx, |pane, cx| pane.send_reply(cx));
                    }),
                },
                cx,
            )
        } else {
            self.closed_notice(cx)
        };
        vec![header, messages, footer]
    }
}

impl Render for SupportTicketPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = ticket_key(&self.ticket_id);
        if query_client::state(&key, cx) == QueryState::default() {
            self.ensure_ticket(cx);
        }
        let failed = query_client::state(&key, cx).is_error();
        let detail = query_client::data::<SupportTicketDetail>(&key, cx).cloned();
        let children = match &detail {
            Some(detail) => self.conversation(detail, window, cx),
            None => self.missing(failed, window, cx),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .children(children)
    }
}
