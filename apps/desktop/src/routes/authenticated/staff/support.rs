use std::rc::Rc;

use gpui::{
    AnyElement, Context, CursorStyle, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, TransitionProperty, WeakEntity, Window, css_ease, div, prelude::*, px,
};
use gpui_phosphor::IconName;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_SUPPORT_STATUS, DEFAULT_SUPPORT_STATUS, SUPPORT_STATUSES, StaffPage, SupportMessage,
    SupportTicket, SupportTicketDetail, format_staff_date, next_page_before, support_status_filter,
    support_status_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    QUICK_TRANSITION, Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    resolve_color, theme_spacing,
};

use super::navigate_staff;
use crate::components::paper::{self, paper};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::staff::staff_panel_header::{StaffPanelHeaderProps, staff_panel_header};
use crate::components::staff::{muted_text, spawn_staff_request};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const LIST_WIDTH: f32 = 360.0;
const TICKET_RADIUS: f32 = 10.0;
const MESSAGE_RADIUS: f32 = 12.0;
const MESSAGE_DATE_FORMAT: &str = "MMM D, h:mm A";
const LIST_SKELETON_COUNT: usize = 6;
const TICKET_SKELETON_COUNT: usize = 4;
const TICKET_SKELETON_LINES: usize = 3;
const REPLY_ROWS: usize = 4;

type TicketPages = Vec<Vec<SupportTicket>>;

fn tickets_key(status: Option<&str>) -> QueryKey {
    QueryKey::new([
        "staff-support".to_owned(),
        status.unwrap_or_default().to_owned(),
    ])
}

fn ticket_key(ticket_id: &str) -> QueryKey {
    QueryKey::new(["staff-support-ticket".to_owned(), ticket_id.to_owned()])
}

fn support_status_color(status: &str) -> Color {
    match status {
        "open" => Color::Warning,
        "awaiting_reply" => Color::Info,
        "resolved" => Color::Success,
        _ => Color::Neutral,
    }
}

pub struct StaffSupport {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    selected_id: Option<String>,
    ensured_ticket: Option<String>,
    reply: Entity<InputState>,
    fetching_next: bool,
    sending: bool,
    updating: bool,
    _subscription: Subscription,
}

impl StaffSupport {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let reply = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(REPLY_ROWS, None)
                .with_placeholder(t("staff:support.replyPlaceholder"))
        });
        let subscription = cx
            .subscribe(&reply, |_support, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        let support = Self {
            chat,
            rest,
            status: SharedString::new_static(DEFAULT_SUPPORT_STATUS),
            selected_id: None,
            ensured_ticket: None,
            reply,
            fetching_next: false,
            sending: false,
            updating: false,
            _subscription: subscription,
        };
        support.ensure_tickets(cx);
        support
    }

    fn status_filter(&self) -> Option<String> {
        support_status_filter(&self.status)
    }

    fn ensure_tickets(&self, cx: &mut Context<Self>) {
        let status = self.status_filter();
        let rest = self.rest.clone();
        let fetch_status = status.clone();
        query_client::ensure_finished(
            &tickets_key(status.as_deref()),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let status = fetch_status.clone();
                async move { rest.staff_support_tickets(status.as_deref(), None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn ensure_ticket(&mut self, ticket_id: &str, cx: &mut Context<Self>) {
        if self.ensured_ticket.as_deref() == Some(ticket_id) {
            return;
        }
        self.ensured_ticket = Some(ticket_id.to_owned());
        let rest = self.rest.clone();
        let fetch_ticket_id = ticket_id.to_owned();
        query_client::ensure(
            &ticket_key(ticket_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let ticket_id = fetch_ticket_id.clone();
                async move { rest.staff_support_ticket(&ticket_id).await }
            },
            cx,
        );
    }

    fn set_status(&mut self, status: SharedString, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_tickets(cx);
        cx.notify();
    }

    fn select(&mut self, ticket_id: String, cx: &mut Context<Self>) {
        self.selected_id = Some(ticket_id);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let status = self.status_filter();
        let rest = self.rest.clone();
        let request_status = status.clone();
        spawn_staff_request(
            async move {
                rest.staff_support_tickets(request_status.as_deref(), Some(&before))
                    .await
            },
            move |support: &mut Self, result, cx| {
                support.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<TicketPages>(
                        &tickets_key(status.as_deref()),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn apply_detail(&self, detail: SupportTicketDetail, cx: &mut Context<Self>) {
        let key = ticket_key(&detail.ticket.id);
        query_client::set_data(&key, detail, QueryOptions::default(), cx);
        let status = self.status_filter();
        query_client::invalidate(
            &["staff-support", status.as_deref().unwrap_or_default()],
            cx,
        );
    }

    fn send_reply(&mut self, ticket_id: String, cx: &mut Context<Self>) {
        let message = self.reply.read(cx).text().trim().to_owned();
        self.sending = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_support_reply(&ticket_id, &message).await },
            |support: &mut Self, result, cx| {
                support.sending = false;
                match result {
                    Ok(detail) => {
                        support
                            .reply
                            .update(cx, |input, cx| input.clear_content(cx));
                        support.apply_detail(detail, cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn update_status(&mut self, ticket_id: String, status: &'static str, cx: &mut Context<Self>) {
        self.updating = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_support_set_status(&ticket_id, status).await },
            |support: &mut Self, result, cx| {
                support.updating = false;
                match result {
                    Ok(detail) => support.apply_detail(detail, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn ticket_row(&self, ticket: &SupportTicket, active: bool, cx: &Context<Self>) -> AnyElement {
        let status_color = resolve_color(
            ColorValue::Theme(support_status_color(&ticket.status)),
            cx.theme(),
        );
        let ticket_id = ticket.id.clone();
        paper(
            PaperProps {
                variant: if active {
                    PaperVariant::Soft
                } else {
                    PaperVariant::Elevation
                },
                color: ColorValue::Theme(if active {
                    Color::Primary
                } else {
                    Color::Neutral
                }),
                ..paper::default_props()
            },
            cx,
        )
        .id(SharedString::from(format!(
            "staff-support-ticket-{}",
            ticket.id
        )))
        .transition_properties(
            &[TransitionProperty::Background],
            QUICK_TRANSITION,
            css_ease,
        )
        .rounded(px(TICKET_RADIUS))
        .p(theme_spacing(1.25))
        .flex_col()
        .gap(theme_spacing(0.5))
        .cursor(CursorStyle::PointingHand)
        .on_click(
            cx.listener(move |support, _event, _window, cx| support.select(ticket_id.clone(), cx)),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::SEMIBOLD)
                .child(ticket.subject.clone()),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .child(format!("@{} · {}", ticket.user.username, ticket.category)),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(status_color)
                .font_weight(FontWeight::BOLD)
                .child(t(&support_status_key(&ticket.status))),
        )
        .into_any_element()
    }

    fn message_card(message: &SupportMessage, cx: &Context<Self>) -> AnyElement {
        let author = if message.is_staff {
            t("staff:support.staff")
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
        .rounded(px(MESSAGE_RADIUS))
        .p(theme_spacing(1.25))
        .flex_col()
        .gap(theme_spacing(0.5))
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

    fn ticket_view(&self, detail: &SupportTicketDetail, cx: &Context<Self>) -> Vec<AnyElement> {
        let ticket = &detail.ticket;
        let status_button =
            |name: &str, label_key: &str, color: Option<Color>, status: &'static str| {
                let ticket_id = ticket.id.clone();
                Button::new(
                    SharedString::from(format!("staff-support-{name}")),
                    t(label_key),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        disabled: self.updating,
                        ..color.map_or_else(crate::components::button::default_props, |color| {
                            ButtonProps {
                                color: color.into(),
                                ..crate::components::button::default_props()
                            }
                        })
                    },
                )
                .on_click(cx.listener(move |support, _event, _window, cx| {
                    support.update_status(ticket_id.clone(), status, cx)
                }))
            };
        let mut elements = vec![
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.25))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::TitleSm)
                                .font_weight(FontWeight::BOLD)
                                .child(ticket.subject.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(cx.theme().typography.colors.muted)
                                .child(ticket.client_line()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(0.75))
                        .child(status_button(
                            "resolve",
                            "staff:support.resolve",
                            None,
                            "resolved",
                        ))
                        .child(status_button(
                            "close",
                            "staff:support.close",
                            Some(Color::Neutral),
                            "closed",
                        )),
                )
                .into_any_element(),
        ];
        elements.extend(
            detail
                .messages
                .iter()
                .map(|message| Self::message_card(message, cx)),
        );
        if ticket.accepts_replies() {
            let reply_empty = self.reply.read(cx).text().trim().is_empty();
            let reply_ticket_id = ticket.id.clone();
            elements.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(Textarea::new(
                        "staff-support-reply",
                        &self.reply,
                        TextareaProps::default(),
                    ))
                    .child(
                        div().flex().child(
                            Button::new(
                                "staff-support-send",
                                if self.sending {
                                    t("staff:support.sending")
                                } else {
                                    t("staff:support.sendReply")
                                },
                                ButtonProps {
                                    disabled: self.sending || reply_empty,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                move |support, _event, _window, cx| {
                                    support.send_reply(reply_ticket_id.clone(), cx)
                                },
                            )),
                        ),
                    )
                    .into_any_element(),
            );
        }
        elements
    }
}

impl Render for StaffSupport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = tickets_key(self.status_filter().as_deref());
        let pages = query_client::data::<TicketPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |ticket| &ticket.id));
        let tickets: Vec<SupportTicket> = pages.into_iter().flatten().collect();
        let active_id = self
            .selected_id
            .clone()
            .or_else(|| tickets.first().map(|ticket| ticket.id.clone()));
        if let Some(active_id) = &active_id {
            self.ensure_ticket(active_id, cx);
        }
        let active_state = active_id
            .as_deref()
            .map(|active_id| query_client::state(&ticket_key(active_id), cx));
        let active_ticket = active_id
            .as_deref()
            .and_then(|active_id| {
                query_client::data::<SupportTicketDetail>(&ticket_key(active_id), cx)
            })
            .cloned();

        let status_page = cx.weak_entity();
        let back_chat = self.chat.clone();
        let status_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: SharedString::new_static(ANY_SUPPORT_STATUS),
            label: t("staff:support.anyStatus").into(),
            variant: None,
            content: None,
        })
        .chain(SUPPORT_STATUSES.iter().map(|status| SelectOption {
            value: SharedString::new_static(status),
            label: t(&support_status_key(status)).into(),
            variant: None,
            content: None,
        }))
        .collect();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.support").into(),
                icon: IconName::Lifebuoy,
                back_label: t("staff:title").into(),
                on_back: Rc::new(move |window, cx| {
                    navigate_staff(&back_chat, StaffPage::Home, window, cx);
                }),
                trailing: Some(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.25))
                        .child(
                            Select::new(
                                "staff-support-status",
                                SelectProps::default(),
                                status_options,
                                Some(self.status.clone()),
                            )
                            .on_change(move |status, _window, cx| {
                                let _ = status_page
                                    .update(cx, |support, cx| support.set_status(status, cx));
                            }),
                        )
                        .into_any_element(),
                ),
            },
            window,
            cx,
        );

        let rows: Vec<AnyElement> = tickets
            .iter()
            .map(|ticket| self.ticket_row(ticket, active_id.as_ref() == Some(&ticket.id), cx))
            .collect();
        let list = paper(
            PaperProps {
                elevation: paper::embossed(2, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_l_0()
        .flex_col()
        .flex_none()
        .w(px(LIST_WIDTH))
        .h_full()
        .gap(theme_spacing(0.75))
        .px(theme_spacing(1.5))
        .py(theme_spacing(1.5))
        .id("staff-support-list")
        .overflow_y_scroll()
        .when(
            is_fetching && !self.fetching_next && tickets.is_empty(),
            |column| {
                column.child(list_skeleton(
                    "staff-support-list-skeleton",
                    LIST_SKELETON_COUNT,
                    ListRowSkeletonProps::default(),
                    cx,
                ))
            },
        )
        .when(!is_fetching && tickets.is_empty(), |column| {
            column.child(muted_text(t("staff:support.empty"), cx).text_center())
        })
        .children(rows)
        .when_some(next_before, |column, before| {
            column.child(
                Button::new(
                    "staff-support-load-more",
                    if self.fetching_next {
                        t("staff:home.loading")
                    } else {
                        t("staff:home.loadMore")
                    },
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        disabled: self.fetching_next,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(move |support, _event, _window, cx| {
                    support.fetch_next_page(before.clone(), cx)
                })),
            )
        });

        let ticket_elements = active_ticket
            .as_ref()
            .map(|detail| self.ticket_view(detail, cx))
            .unwrap_or_default();
        let loading_ticket = active_state.is_some_and(|state| state.is_loading());
        let detail = paper(
            PaperProps {
                elevation: paper::embossed(2, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_l_0()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(theme_spacing(1.0))
        .px(if breakpoint == Breakpoint::Xs {
            theme_spacing(1.5)
        } else {
            theme_spacing(3.0)
        })
        .py(theme_spacing(1.5))
        .id("staff-support-detail")
        .overflow_y_scroll()
        .when(active_id.is_none(), |column| {
            column.child(muted_text(t("staff:support.selectTicket"), cx))
        })
        .when(loading_ticket, |column| {
            column.child(list_skeleton(
                "staff-support-ticket-skeleton",
                TICKET_SKELETON_COUNT,
                ListRowSkeletonProps {
                    leading: ListRowSkeletonLeading::Avatar,
                    lines: TICKET_SKELETON_LINES,
                    action: false,
                },
                cx,
            ))
        })
        .children(ticket_elements);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(list)
                    .child(detail),
            )
    }
}
