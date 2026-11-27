use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Subscription, WeakEntity, Window, div,
    prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::staff::format_staff_date;
use mutualzz_client::support::{SupportMessage, SupportTicketDetail, status_text};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use super::{
    CARD_RADIUS, MAX_CONTENT_WIDTH, MESSAGE_DATE_FORMAT, exit_support, navigate_support, ticket_key,
};
use crate::components::paper::{self, paper};
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::spawn_staff_request;
use crate::components::support::support_header::{
    SupportHeaderBack, SupportHeaderProps, support_header,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const REPLY_ROWS: usize = 4;
const SKELETON_COUNT: usize = 3;
const SKELETON_LINES: usize = 3;
const XS_GUTTER: f32 = 8.0;

pub struct SupportTicketPage {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    ticket_id: String,
    reply: Entity<InputState>,
    sending: bool,
    _subscription: Subscription,
}

impl SupportTicketPage {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        ticket_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let reply = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(REPLY_ROWS, None)
                .with_placeholder(t("common:support.writeReply"))
        });
        let subscription = cx.subscribe(&reply, |_page, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        let fetch_rest = rest.clone();
        let fetch_ticket_id = ticket_id.clone();
        query_client::ensure(
            &ticket_key(&ticket_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let ticket_id = fetch_ticket_id.clone();
                async move { rest.support_ticket(&ticket_id).await }
            },
            cx,
        );
        Self {
            chat,
            rest,
            ticket_id,
            reply,
            sending: false,
            _subscription: subscription,
        }
    }

    pub fn ticket_id(&self) -> &str {
        &self.ticket_id
    }

    fn send_reply(&mut self, cx: &mut Context<Self>) {
        let message = self.reply.read(cx).text().trim().to_owned();
        let ticket_id = self.ticket_id.clone();
        self.sending = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.reply_support_ticket(&ticket_id, &message).await },
            |page: &mut Self, result, cx| {
                page.sending = false;
                match result {
                    Ok(detail) => {
                        page.reply.update(cx, |input, cx| input.clear_content(cx));
                        query_client::set_data(
                            &ticket_key(&page.ticket_id),
                            detail,
                            QueryOptions::default(),
                            cx,
                        );
                        query_client::invalidate(&["support-tickets"], cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn message_card(message: &SupportMessage, cx: &Context<Self>) -> AnyElement {
        let author = if message.is_staff {
            t("common:support.staffLabel")
        } else {
            message.author.display_name().to_owned()
        };
        paper(
            PaperProps {
                variant: if message.is_staff {
                    PaperVariant::Soft
                } else {
                    PaperVariant::Outlined
                },
                color: ColorValue::Theme(if message.is_staff {
                    Color::Primary
                } else {
                    Color::Neutral
                }),
                ..paper::default_props()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(1.5))
        .flex_col()
        .gap(theme_spacing(0.5))
        .w_full()
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .child(format!(
                    "{author} · {}",
                    format_staff_date(&message.created_at, MESSAGE_DATE_FORMAT)
                )),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .child(message.body.clone()),
        )
        .into_any_element()
    }
}

impl Render for SupportTicketPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact =
            breakpoint_for_width(f32::from(window.viewport_size().width)) == Breakpoint::Xs;
        let key = ticket_key(&self.ticket_id);
        let is_loading = query_client::state(&key, cx).is_loading();
        let detail = query_client::data::<SupportTicketDetail>(&key, cx).cloned();
        let muted = cx.theme().typography.colors.muted;

        let back_chat = self.chat.clone();
        let exit_chat = self.chat.clone();
        let header = support_header(
            SupportHeaderProps {
                title: detail
                    .as_ref()
                    .map(|detail| detail.ticket.subject.clone())
                    .unwrap_or_else(|| t("common:support.myTickets"))
                    .into(),
                icon: None,
                back: Some(SupportHeaderBack {
                    label: t("common:support.myTickets").into(),
                    on_back: Rc::new(move |window, cx| {
                        navigate_support(
                            &back_chat,
                            AppRoute::SupportTickets { new: false },
                            window,
                            cx,
                        )
                    }),
                }),
                on_exit: Some(Rc::new(move |window, cx| {
                    exit_support(&exit_chat, window, cx)
                })),
            },
            window,
            cx,
        );

        let closed = detail
            .as_ref()
            .is_some_and(|detail| !detail.ticket.accepts_replies());
        let summary = detail.as_ref().map(|detail| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .w_full()
                .max_w(px(MAX_CONTENT_WIDTH))
                .child(format!(
                    "{} · {}",
                    detail.ticket.category,
                    status_text(&detail.ticket.status)
                ))
        });
        let messages: Vec<AnyElement> = detail
            .as_ref()
            .map(|detail| {
                detail
                    .messages
                    .iter()
                    .map(|message| Self::message_card(message, cx))
                    .collect()
            })
            .unwrap_or_default();
        let reply_box = (detail.is_some() && !closed).then(|| {
            let reply_empty = self.reply.read(cx).text().trim().is_empty();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .mt(theme_spacing(1.0))
                .child(Textarea::new(
                    "support-ticket-reply",
                    &self.reply,
                    TextareaProps::default(),
                ))
                .child(
                    div().flex().child(
                        Button::new(
                            "support-ticket-send",
                            if self.sending {
                                t("settings:account.sending")
                            } else {
                                t("common:support.sendReply")
                            },
                            ButtonProps {
                                disabled: self.sending || reply_empty,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(|page, _event, _window, cx| page.send_reply(cx))),
                    ),
                )
        });
        let thread = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .w_full()
            .max_w(px(MAX_CONTENT_WIDTH))
            .when(is_loading, |column| {
                column.child(list_skeleton(
                    "support-ticket-skeleton",
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        lines: SKELETON_LINES,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .children(messages)
            .children(reply_box)
            .when(closed, |column| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("common:support.ticketClosedHint")),
                )
            });

        let gutter = if compact {
            px(XS_GUTTER)
        } else {
            theme_spacing(3.0)
        };
        div()
            .flex()
            .flex_col()
            .size_full()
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
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.0))
                .flex_1()
                .min_h_0()
                .w_full()
                .px(gutter)
                .py(gutter)
                .id("support-ticket-scroll")
                .overflow_y_scroll()
                .children(summary)
                .child(thread),
            )
    }
}
