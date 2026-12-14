use gpui::{
    AnyElement, App, ClickEvent, Context, Div, SharedString, Stateful, Window, div, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{DATE_TIME_FORMAT, LinkSignal, format_staff_date};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography, Surface,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper;
use crate::components::staff::shadowless_paper;
use crate::components::staff::spawn_staff_request;
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::toast;
use crate::stores::query_client;

pub const LINK_SIGNALS_KEY: &str = "staff-link-signals";

const CARD_RADIUS: f32 = 10.0;

pub fn link_signal_key(subject_type: &str, subject_id: &str) -> QueryKey {
    QueryKey::new([
        LINK_SIGNALS_KEY.to_owned(),
        subject_type.to_owned(),
        subject_id.to_owned(),
    ])
}

pub fn link_signal_list_key(subject_type: &str) -> QueryKey {
    QueryKey::new([
        LINK_SIGNALS_KEY.to_owned(),
        "list".to_owned(),
        subject_type.to_owned(),
    ])
}

pub fn ensure_link_signal(rest: &RestClient, subject_type: &str, subject_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let fetch_type = subject_type.to_owned();
    let fetch_id = subject_id.to_owned();
    query_client::ensure(
        &link_signal_key(subject_type, subject_id),
        QueryOptions::default(),
        move || {
            let rest = rest.clone();
            let subject_type = fetch_type.clone();
            let subject_id = fetch_id.clone();
            async move { rest.staff_link_signal(&subject_type, &subject_id).await }
        },
        cx,
    );
}

pub fn link_signal_shown(subject_type: &str, subject_id: &str, cx: &App) -> bool {
    query_client::data::<Option<LinkSignal>>(&link_signal_key(subject_type, subject_id), cx)
        .is_some_and(|signal| {
            signal
                .as_ref()
                .is_some_and(LinkSignal::shown_on_detail_page)
        })
}

pub fn review_link_signal<Owner: 'static>(
    rest: &RestClient,
    signal: &LinkSignal,
    finish: impl FnOnce(&mut Owner, &mut Context<Owner>) + 'static,
    cx: &mut Context<Owner>,
) {
    let rest = rest.clone();
    let subject_type = signal.subject_type.clone();
    let subject_id = signal.subject_id.clone();
    let key = link_signal_key(&subject_type, &subject_id);
    spawn_staff_request(
        async move {
            rest.staff_link_signal_review(&subject_type, &subject_id)
                .await
        },
        move |owner: &mut Owner, result, cx| {
            match result {
                Ok(updated) => {
                    query_client::set_data(&key, Some(updated), QueryOptions::default(), cx);
                    query_client::invalidate(&[LINK_SIGNALS_KEY, "list"], cx);
                    invalidate_queue_counts(cx);
                    toast::show_success(t("staff:linkSignals.markedReviewed"), cx);
                }
                Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
            }
            finish(owner, cx);
        },
        cx,
    );
}

fn detail_line(text: String, cx: &App) -> Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .child(text)
}

pub fn link_signal_card(
    signal: &LinkSignal,
    header: Option<AnyElement>,
    reviewing: bool,
    on_review: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Surface> {
    let theme = cx.theme();
    let danger = theme.colors.danger;
    let muted = theme.typography.colors.muted;
    let percent = signal.percent();
    let id = format!(
        "staff-link-signal-{}-{}",
        signal.subject_type, signal.subject_id
    );

    let stats = t_args(
        signal.stats_key(),
        &[
            ("count", &signal.bare_link_count),
            ("total", &signal.total),
            ("percent", &percent),
        ],
    );
    let mut updated = t_args(
        "staff:linkSignals.updated",
        &[(
            "date",
            &format_staff_date(&signal.computed_at, DATE_TIME_FORMAT),
        )],
    );
    if let Some(flagged_at) = signal.first_flagged_at.as_deref() {
        let flagged = t_args(
            "staff:linkSignals.flaggedSince",
            &[("date", &format_staff_date(flagged_at, DATE_TIME_FORMAT))],
        );
        updated = format!("{updated} · {flagged}");
    }
    let reviewed = signal.reviewed_at.as_deref().map(|reviewed_at| {
        let name = signal
            .reviewed_by
            .as_ref()
            .map_or("?", |user| user.display_name());
        t_args(
            "staff:linkSignals.reviewedBy",
            &[
                ("name", &name),
                ("date", &format_staff_date(reviewed_at, DATE_TIME_FORMAT)),
            ],
        )
    });

    let header = header.unwrap_or_else(|| {
        div()
            .typography(TypographyLevel::BodySm)
            .font_weight(gpui::FontWeight::BOLD)
            .child(t("staff:linkSignals.title"))
            .into_any_element()
    });

    let badge = div()
        .typography(TypographyLevel::BodyXs)
        .font_weight(gpui::FontWeight::BOLD)
        .whitespace_nowrap()
        .text_color(if signal.flagged { danger } else { muted })
        .child(if signal.flagged {
            format!("{percent}%")
        } else {
            t("staff:linkSignals.notFlagged").to_uppercase()
        });

    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Soft,
            elevation: paper::embossed(1, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(id.clone()))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(1.5))
    .flex_row()
    .justify_between()
    .items_start()
    .gap(theme_spacing(1.0))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.25))
            .min_w_0()
            .child(header)
            .child(div().typography(TypographyLevel::BodySm).child(stats))
            .when_some(signal.authors, |column, authors| {
                column.child(detail_line(
                    t_args("staff:linkSignals.authors", &[("count", &authors)]),
                    cx,
                ))
            })
            .when(!signal.top_domains.is_empty(), |column| {
                column.child(detail_line(
                    t_args(
                        "staff:linkSignals.domains",
                        &[("domains", &signal.domains_text())],
                    ),
                    cx,
                ))
            })
            .child(detail_line(updated, cx))
            .when_some(reviewed, |column, reviewed| {
                column.child(detail_line(reviewed, cx))
            }),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(theme_spacing(0.5))
            .child(badge)
            .when(signal.needs_review(), |column| {
                column.child(
                    Button::new(
                        SharedString::from(format!("{id}-review")),
                        t("staff:linkSignals.markReviewed"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            variant: Variant::Soft,
                            disabled: reviewing,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        on_review(event, window, cx);
                    }),
                )
            }),
    )
}

pub struct StaffLinkSignalSection {
    rest: RestClient,
    subject_type: String,
    subject_id: String,
    reviewing: bool,
}

impl StaffLinkSignalSection {
    pub fn new(
        rest: RestClient,
        subject_type: &str,
        subject_id: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_link_signal(&rest, subject_type, subject_id, cx);
        Self {
            rest,
            subject_type: subject_type.to_owned(),
            subject_id: subject_id.to_owned(),
            reviewing: false,
        }
    }

    fn review(&mut self, signal: LinkSignal, cx: &mut Context<Self>) {
        if self.reviewing {
            return;
        }
        self.reviewing = true;
        review_link_signal(
            &self.rest,
            &signal,
            |section: &mut Self, _cx| section.reviewing = false,
            cx,
        );
        cx.notify();
    }
}

impl Render for StaffLinkSignalSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = link_signal_key(&self.subject_type, &self.subject_id);
        let signal = query_client::data::<Option<LinkSignal>>(&key, cx)
            .cloned()
            .flatten()
            .filter(LinkSignal::shown_on_detail_page);
        let Some(signal) = signal else {
            return div().into_any_element();
        };
        let review_signal = signal.clone();
        let section = cx.weak_entity();
        link_signal_card(
            &signal,
            None,
            self.reviewing,
            move |_event, _window, cx| {
                let review_signal = review_signal.clone();
                let _ = section.update(cx, |section, cx| section.review(review_signal, cx));
            },
            cx,
        )
        .into_any_element()
    }
}
