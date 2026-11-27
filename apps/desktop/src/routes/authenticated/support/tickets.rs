use std::rc::Rc;

use gpui::{
    AnyElement, Context, CursorStyle, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::IconName;
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::staff::format_staff_date;
use mutualzz_client::support::{
    DEFAULT_SUPPORT_CATEGORY, NewSupportTicket, SUPPORT_CATEGORIES, SupportTicket,
    has_pending_ticket, next_support_page_before, shows_create_form, shows_new_ticket_button,
    status_badge, support_category_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    PaperVariant, Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, TypographyLevel, Variant, breakpoint_for_width, resolve_color,
    theme_spacing,
};

use super::{
    CARD_RADIUS, MAX_CONTENT_WIDTH, MESSAGE_DATE_FORMAT, navigate_support, ticket_key, tickets_key,
};
use crate::components::paper::{self, paper};
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::spawn_staff_request;
use crate::components::support::support_header::{
    SupportHeaderBack, SupportHeaderProps, support_header,
};
use crate::components::support::support_status_color;
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const MESSAGE_ROWS: usize = 5;
const SKELETON_COUNT: usize = 4;
const ROW_RADIUS: f32 = 12.0;
const XS_GUTTER: f32 = 8.0;

type TicketPages = Vec<Vec<SupportTicket>>;

pub struct SupportTicketsPage {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    requested_new: bool,
    category: SharedString,
    subject: Entity<InputState>,
    message: Entity<InputState>,
    creating: bool,
    fetching_next: bool,
    _subscriptions: Vec<Subscription>,
}

impl SupportTicketsPage {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        requested_new: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let subject = cx
            .new(|cx| InputState::new(cx).with_placeholder(t("common:support.subjectPlaceholder")));
        let message = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(MESSAGE_ROWS, None)
                .with_placeholder(t("common:support.describeIssue"))
        });
        let subscriptions = vec![
            cx.subscribe(&subject, |_page, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            }),
            cx.subscribe(&message, |_page, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            }),
        ];
        let page = Self {
            chat,
            rest,
            requested_new,
            category: SharedString::new_static(DEFAULT_SUPPORT_CATEGORY),
            subject,
            message,
            creating: false,
            fetching_next: false,
            _subscriptions: subscriptions,
        };
        page.ensure_tickets(cx);
        page
    }

    pub fn set_requested_new(&mut self, requested_new: bool, cx: &mut Context<Self>) {
        self.requested_new = requested_new;
        cx.notify();
    }

    fn ensure_tickets(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure_finished(
            &tickets_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move { rest.support_tickets(None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.support_tickets(Some(&before)).await },
            |page: &mut Self, result, cx| {
                page.fetching_next = false;
                if let Ok(next_page) = result {
                    query_client::update_data::<TicketPages>(
                        &tickets_key(),
                        |pages| pages.push(next_page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn create_ticket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let window_handle = window.window_handle();
        let category = self.category.to_string();
        let subject = self.subject.read(cx).text().trim().to_owned();
        let message = self.message.read(cx).text().trim().to_owned();
        self.creating = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move {
                rest.create_support_ticket(NewSupportTicket {
                    category: &category,
                    subject: &subject,
                    message: &message,
                })
                .await
            },
            move |page: &mut Self, result, cx| {
                page.creating = false;
                match result {
                    Ok(detail) => {
                        page.subject.update(cx, |input, cx| input.clear_content(cx));
                        page.message.update(cx, |input, cx| input.clear_content(cx));
                        let ticket_id = detail.ticket.id.clone();
                        query_client::set_data(
                            &ticket_key(&ticket_id),
                            detail,
                            QueryOptions::default(),
                            cx,
                        );
                        query_client::invalidate(&["support-tickets"], cx);
                        let chat = page.chat.clone();
                        cx.defer(move |cx| {
                            let _ = window_handle.update(cx, |_root, window, cx| {
                                navigate_support(
                                    &chat,
                                    AppRoute::SupportTicket(ticket_id),
                                    window,
                                    cx,
                                )
                            });
                        });
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn create_form(&self, cx: &Context<Self>) -> AnyElement {
        let category_page = cx.weak_entity();
        let options: Vec<SelectOption> = SUPPORT_CATEGORIES
            .iter()
            .map(|category| SelectOption {
                value: SharedString::new_static(category),
                label: t(&support_category_key(category)).into(),
                variant: None,
                content: None,
            })
            .collect();
        let missing_text = self.subject.read(cx).text().trim().is_empty()
            || self.message.read(cx).text().trim().is_empty();
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                elevation: paper::embossed(2, 0),
                ..paper::default_props()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(2.0))
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .typography(TypographyLevel::TitleSm)
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("common:support.contactSupport")),
        )
        .child(
            Select::new(
                "support-ticket-category",
                SelectProps::default(),
                options,
                Some(self.category.clone()),
            )
            .on_change(move |category, _window, cx| {
                let _ = category_page.update(cx, |page, cx| {
                    page.category = category;
                    cx.notify();
                });
            }),
        )
        .child(Input::new(
            "support-ticket-subject",
            &self.subject,
            InputProps {
                full_width: true,
                ..InputProps::default()
            },
        ))
        .child(Textarea::new(
            "support-ticket-message",
            &self.message,
            TextareaProps::default(),
        ))
        .child(
            div().flex().child(
                Button::new(
                    "support-ticket-submit",
                    if self.creating {
                        t("common:report.submitting")
                    } else {
                        t("common:support.submitTicket")
                    },
                    ButtonProps {
                        disabled: self.creating || missing_text,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|page, _event, window, cx| page.create_ticket(window, cx))),
            ),
        )
        .into_any_element()
    }

    fn ticket_row(&self, ticket: &SupportTicket, cx: &Context<Self>) -> AnyElement {
        let status_color = resolve_color(
            ColorValue::Theme(support_status_color(&ticket.status)),
            cx.theme(),
        );
        let chat = self.chat.clone();
        let ticket_id = ticket.id.clone();
        let updated = t_args(
            "common:support.updatedAt",
            &[(
                "date",
                &format_staff_date(&ticket.last_message_at, MESSAGE_DATE_FORMAT),
            )],
        );
        paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: paper::embossed(2, 0),
                ..paper::default_props()
            },
            cx,
        )
        .id(SharedString::from(format!("support-ticket-{}", ticket.id)))
        .rounded(px(ROW_RADIUS))
        .p(theme_spacing(1.5))
        .flex_col()
        .gap(theme_spacing(0.75))
        .cursor(CursorStyle::PointingHand)
        .on_click(move |_event, window, cx| {
            navigate_support(
                &chat,
                AppRoute::SupportTicket(ticket_id.clone()),
                window,
                cx,
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ticket.subject.clone()),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(status_color)
                        .font_weight(FontWeight::BOLD)
                        .child(status_badge(&ticket.status)),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(format!(
                    "{} · {updated}",
                    t(&support_category_key(&ticket.category))
                )),
        )
        .into_any_element()
    }
}

impl Render for SupportTicketsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact =
            breakpoint_for_width(f32::from(window.viewport_size().width)) == Breakpoint::Xs;
        let key = tickets_key();
        let pages = query_client::data::<TicketPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages.last().and_then(|page| next_support_page_before(page));
        let tickets: Vec<SupportTicket> = pages.into_iter().flatten().collect();
        let pending = has_pending_ticket(&tickets);
        let show_create_form = shows_create_form(&tickets, self.requested_new);
        let show_new_button = shows_new_ticket_button(&tickets, self.requested_new);
        let muted = cx.theme().typography.colors.muted;

        let back_chat = self.chat.clone();
        let header = support_header(
            SupportHeaderProps {
                title: t("common:support.myTickets").into(),
                icon: Some(IconName::Lifebuoy),
                back: Some(SupportHeaderBack {
                    label: t("settings:helpAndSupport").into(),
                    on_back: Rc::new(move |window, cx| {
                        navigate_support(&back_chat, AppRoute::Support, window, cx)
                    }),
                }),
                on_exit: Some({
                    let exit_chat = self.chat.clone();
                    Rc::new(move |window, cx| super::exit_support(&exit_chat, window, cx))
                }),
            },
            window,
            cx,
        );

        let new_ticket_chat = self.chat.clone();
        let rows: Vec<AnyElement> = tickets
            .iter()
            .map(|ticket| self.ticket_row(ticket, cx))
            .collect();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(MAX_CONTENT_WIDTH))
            .when(pending, |column| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("common:support.pendingTicketExists")),
                )
            })
            .when(show_create_form, |column| {
                column.child(self.create_form(cx))
            })
            .when(show_new_button, |column| {
                column.child(
                    div().flex().child(
                        Button::new(
                            "support-new-ticket",
                            t("common:support.newTicket"),
                            ButtonProps {
                                variant: Variant::Soft,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            navigate_support(
                                &new_ticket_chat,
                                AppRoute::SupportTickets { new: true },
                                window,
                                cx,
                            )
                        }),
                    ),
                )
            })
            .when(
                is_fetching && !self.fetching_next && tickets.is_empty(),
                |column| {
                    column.child(list_skeleton(
                        "support-tickets-skeleton",
                        SKELETON_COUNT,
                        ListRowSkeletonProps::default(),
                        cx,
                    ))
                },
            )
            .when(
                !is_fetching && tickets.is_empty() && !self.requested_new,
                |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .text_center()
                            .child(t("common:support.noTickets")),
                    )
                },
            )
            .children(rows)
            .when_some(next_before, |column, before| {
                column.child(
                    div().flex().justify_center().child(
                        Button::new(
                            "support-tickets-load-more",
                            if self.fetching_next {
                                t("common:support.loading")
                            } else {
                                t("common:support.loadMore")
                            },
                            ButtonProps {
                                color: Color::Neutral.into(),
                                variant: Variant::Soft,
                                disabled: self.fetching_next,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |page, _event, _window, cx| {
                                page.fetch_next_page(before.clone(), cx)
                            },
                        )),
                    ),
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
                .flex_1()
                .min_h_0()
                .w_full()
                .px(gutter)
                .py(gutter)
                .id("support-tickets-scroll")
                .overflow_y_scroll()
                .child(content),
            )
    }
}
