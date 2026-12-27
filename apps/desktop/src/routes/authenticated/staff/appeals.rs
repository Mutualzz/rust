use std::collections::HashMap;

use gpui::{
    AnyElement, Context, Entity, FontWeight, HighlightStyle, IntoElement, Render, SharedString,
    StyledText, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_APPEAL_STATUS, APPEAL_STATUSES, Appeal, DATE_TIME_FORMAT, DEFAULT_APPEAL_STATUS, StaffPage,
    appeal_status_filter, appeal_status_key, format_staff_date, next_page_before,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_report_labels::staff_status_badge;
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{
    load_more_button, muted_text, shadowless_paper, spawn_staff_request,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 640.0;
const CARD_RADIUS: f32 = 10.0;
const MESSAGE_OPACITY: f32 = 0.85;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;
const RESPONSE_ROWS: usize = 2;

type AppealPages = Vec<Vec<Appeal>>;

fn appeals_key(status: Option<&str>) -> QueryKey {
    QueryKey::new([
        "staff-appeals".to_owned(),
        status.unwrap_or_default().to_owned(),
    ])
}

pub(super) fn appeal_status_color(status: &str) -> Color {
    match status {
        "pending" => Color::Warning,
        "accepted" => Color::Success,
        "rejected" => Color::Danger,
        _ => Color::Neutral,
    }
}

struct ResponseDraft {
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub struct StaffAppeals {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    drafts: HashMap<String, ResponseDraft>,
    fetching_next: bool,
    deciding: bool,
}

impl StaffAppeals {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let appeals = Self {
            chat,
            rest,
            status: SharedString::new_static(DEFAULT_APPEAL_STATUS),
            drafts: HashMap::new(),
            fetching_next: false,
            deciding: false,
        };
        appeals.ensure_appeals(cx);
        appeals
    }

    fn status_filter(&self) -> Option<String> {
        appeal_status_filter(&self.status)
    }

    fn ensure_appeals(&self, cx: &mut Context<Self>) {
        let status = self.status_filter();
        let rest = self.rest.clone();
        let fetch_status = status.clone();
        query_client::ensure_finished(
            &appeals_key(status.as_deref()),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let status = fetch_status.clone();
                async move { rest.staff_appeals(status.as_deref(), None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_status(&mut self, status: SharedString, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_appeals(cx);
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
                rest.staff_appeals(request_status.as_deref(), Some(&before))
                    .await
            },
            move |appeals: &mut Self, result, cx| {
                appeals.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<AppealPages>(
                        &appeals_key(status.as_deref()),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn draft_input(&mut self, appeal_id: &str, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(draft) = self.drafts.get(appeal_id) {
            return draft.input.clone();
        }
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(RESPONSE_ROWS, None)
                .with_placeholder(t("staff:appeals.responsePlaceholder"))
        });
        let subscription = cx
            .subscribe(&input, |_appeals, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        self.drafts.insert(
            appeal_id.to_owned(),
            ResponseDraft {
                input: input.clone(),
                _subscription: subscription,
            },
        );
        input
    }

    fn decide(&mut self, appeal_id: String, status: &'static str, cx: &mut Context<Self>) {
        let staff_response = self
            .drafts
            .get(&appeal_id)
            .map(|draft| draft.input.read(cx).text().to_owned())
            .filter(|response| !response.is_empty());
        self.deciding = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move {
                rest.staff_decide_appeal(&appeal_id, status, staff_response.as_deref())
                    .await
            },
            |appeals: &mut Self, result, cx| {
                appeals.deciding = false;
                match result {
                    Ok(()) => {
                        query_client::invalidate(&["staff-appeals"], cx);
                        invalidate_queue_counts(cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn appeal_card(&mut self, appeal: &Appeal, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let name = appeal.user.display_name().to_owned();
        let name_length = name.len();
        let title = match &appeal.space {
            Some(space) => format!("{name} · {}", space.name),
            None => name,
        };
        let created = format_staff_date(&appeal.created_at, DATE_TIME_FORMAT);
        let subtitle = if appeal.space.is_some() {
            format!("{} · {created}", t("staff:appeals.spaceLockdownAppeal"))
        } else {
            created
        };
        let account_chat = self.chat.clone();
        let account_id = appeal.user.id.clone();
        let draft = appeal
            .is_pending()
            .then(|| self.draft_input(&appeal.id, cx));
        let decision_button = |appeals: &Self,
                               name: &str,
                               label_key: &str,
                               color: Color,
                               status: &'static str,
                               cx: &mut Context<Self>| {
            let appeal_id = appeal.id.clone();
            Button::new(
                SharedString::from(format!("staff-appeal-{name}-{}", appeal.id)),
                t(label_key),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: color.into(),
                    variant: Variant::Soft,
                    disabled: appeals.deciding,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(cx.listener(move |appeals, _event, _window, cx| {
                appeals.decide(appeal_id.clone(), status, cx)
            }))
        };
        let decision = draft.map(|input| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(Textarea::new(
                    SharedString::from(format!("staff-appeal-response-{}", appeal.id)),
                    &input,
                    TextareaProps::default(),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.0))
                        .child(decision_button(
                            self,
                            "accept",
                            "staff:appeals.accept",
                            Color::Success,
                            "accepted",
                            cx,
                        ))
                        .child(decision_button(
                            self,
                            "reject",
                            "staff:appeals.reject",
                            Color::Danger,
                            "rejected",
                            cx,
                        )),
                )
        });
        let reviewed = (!appeal.is_pending())
            .then_some(appeal.reviewed_by.as_ref())
            .flatten()
            .map(|reviewer| {
                let mut decided = t_args(
                    "staff:appeals.decidedBy",
                    &[
                        ("status", &t(&appeal_status_key(&appeal.status))),
                        ("name", &reviewer.display_name()),
                    ],
                );
                if let Some(reviewed_at) = &appeal.reviewed_at {
                    decided.push_str(" · ");
                    decided.push_str(&format_staff_date(reviewed_at, DATE_TIME_FORMAT));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .when_some(appeal.staff_response.clone(), |column, response| {
                        column.child(div().typography(TypographyLevel::BodySm).child(t_args(
                            "staff:appeals.staffResponse",
                            &[("text", &response)],
                        )))
                    })
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(decided),
                    )
            });

        shadowless_paper(
            PaperProps {
                variant: PaperVariant::Soft,
                elevation: paper::embossed(1, 0),
                ..PaperProps::default()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(1.5))
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_start()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .min_w_0()
                        .child(div().typography(TypographyLevel::BodySm).child(
                            StyledText::new(title).with_highlights([(
                                0..name_length,
                                HighlightStyle {
                                    font_weight: Some(FontWeight::BOLD),
                                    ..HighlightStyle::default()
                                },
                            )]),
                        ))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(subtitle),
                        ),
                )
                .child(staff_status_badge(
                    t(&appeal_status_key(&appeal.status)),
                    appeal_status_color(&appeal.status),
                    cx,
                )),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .opacity(MESSAGE_OPACITY)
                .child(appeal.message.clone()),
        )
        .child(
            div().flex().child(
                Button::new(
                    SharedString::from(format!("staff-appeal-account-{}", appeal.id)),
                    t("staff:appeals.viewAccount"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    navigate_staff(
                        &account_chat,
                        StaffPage::User(account_id.clone()),
                        window,
                        cx,
                    );
                }),
            ),
        )
        .children(decision)
        .children(reviewed)
        .into_any_element()
    }
}

impl Render for StaffAppeals {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = appeals_key(self.status_filter().as_deref());
        let pages = query_client::data::<AppealPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |appeal| &appeal.id));
        let appeals: Vec<Appeal> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = appeals
            .iter()
            .map(|appeal| self.appeal_card(appeal, cx))
            .collect();

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.appeals").into(),
                icon: Some(staff_header_icon(IconName::Gavel, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let status_page = cx.weak_entity();
        let status_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: SharedString::new_static(ANY_APPEAL_STATUS),
            label: t("staff:appeals.anyStatus").into(),
            variant: None,
            content: None,
        })
        .chain(APPEAL_STATUSES.iter().map(|status| SelectOption {
            value: SharedString::new_static(status),
            label: t(&appeal_status_key(status)).into(),
            variant: None,
            content: None,
        }))
        .collect();

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                Select::new(
                    "staff-appeals-status",
                    SelectProps::default(),
                    status_options,
                    Some(self.status.clone()),
                )
                .on_change(move |status, _window, cx| {
                    let _ = status_page.update(cx, |appeals, cx| appeals.set_status(status, cx));
                }),
            )
            .when(is_fetching && appeals.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-appeals-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        lines: SKELETON_LINES,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .when(!is_fetching && appeals.is_empty(), |column| {
                column.child(muted_text(t("staff:appeals.empty"), cx).text_center())
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(cards),
            )
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-appeals-load-more",
                    self.fetching_next,
                    cx.listener(move |appeals, _event, _window, cx| {
                        appeals.fetch_next_page(before.clone(), cx)
                    }),
                ))
            });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-appeals-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
