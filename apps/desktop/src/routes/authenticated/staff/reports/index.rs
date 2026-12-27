use std::rc::Rc;

use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, IntoElement, Render, SharedString, StyledText,
    WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_REPORT_FILTER, DEFAULT_REPORT_STATUS, REPORT_STATUSES, REPORT_TARGET_TYPES, Report,
    ReportFilters, StaffPage, next_page_before, report_status_key, report_target_type_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, Select, SelectOption, SelectProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::{ReportAction, ReportActionState, report_actions_row};
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_report_labels::{
    report_reason_label, report_status_badge, reported_by_line, reviewed_by_line,
};
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{
    load_more_button, muted_text, shadowless_paper, spawn_staff_request,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 640.0;
const CARD_RADIUS: f32 = 10.0;
const DESCRIPTION_OPACITY: f32 = 0.85;
const SKELETON_COUNT: usize = 5;

type ReportPages = Vec<Vec<Report>>;

fn reports_key(filters: &ReportFilters) -> QueryKey {
    QueryKey::new([
        "staff-reports".to_owned(),
        filters.status.clone().unwrap_or_default(),
        filters.target_type.clone().unwrap_or_default(),
    ])
}

fn filter_options(
    values: &[&'static str],
    any_key: &str,
    label_key: fn(&str) -> String,
) -> Vec<SelectOption> {
    std::iter::once(SelectOption {
        value: SharedString::new_static(ANY_REPORT_FILTER),
        label: t(any_key).into(),
        variant: None,
        content: None,
    })
    .chain(values.iter().map(|value| SelectOption {
        value: SharedString::new_static(value),
        label: t(&label_key(value)).into(),
        variant: None,
        content: None,
    }))
    .collect()
}

fn refresh_reports(cx: &mut gpui::App) {
    query_client::invalidate(&["staff-reports"], cx);
    invalidate_queue_counts(cx);
}

pub struct StaffReports {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    target_type: SharedString,
    fetching_next: bool,
    actions: ReportActionState,
}

impl StaffReports {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let reports = Self {
            chat,
            rest,
            status: SharedString::new_static(DEFAULT_REPORT_STATUS),
            target_type: SharedString::new_static(ANY_REPORT_FILTER),
            fetching_next: false,
            actions: ReportActionState::default(),
        };
        reports.ensure_reports(cx);
        reports
    }

    fn filters(&self) -> ReportFilters {
        ReportFilters::new(&self.status, &self.target_type)
    }

    fn ensure_reports(&self, cx: &mut Context<Self>) {
        let filters = self.filters();
        let rest = self.rest.clone();
        let fetch_filters = filters.clone();
        query_client::ensure_finished(
            &reports_key(&filters),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let filters = fetch_filters.clone();
                async move { rest.staff_reports(&filters, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_status(&mut self, status: SharedString, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_reports(cx);
        cx.notify();
    }

    fn set_target_type(&mut self, target_type: SharedString, cx: &mut Context<Self>) {
        self.target_type = target_type;
        self.ensure_reports(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let filters = self.filters();
        let rest = self.rest.clone();
        spawn_staff_request(
            {
                let filters = filters.clone();
                async move { rest.staff_reports(&filters, Some(&before)).await }
            },
            move |reports: &mut Self, result, cx| {
                reports.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<ReportPages>(
                        &reports_key(&filters),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn run_action(&mut self, report_id: String, action: ReportAction, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        match action {
            ReportAction::SetStatus(status) => {
                self.actions.updating_status = true;
                spawn_staff_request(
                    async move { rest.staff_update_report_status(&report_id, status).await },
                    |reports: &mut Self, result, cx| {
                        reports.actions.updating_status = false;
                        match result {
                            Ok(()) => refresh_reports(cx),
                            Err(error) => {
                                toast::show_error(mutualzz_client::rest_message(&error), cx)
                            }
                        }
                    },
                    cx,
                );
            }
            ReportAction::Takedown => {
                self.actions.taking_down = true;
                spawn_staff_request(
                    async move { rest.staff_report_takedown(&report_id).await },
                    |reports: &mut Self, result, cx| {
                        reports.actions.taking_down = false;
                        match result {
                            Ok(outcome) => {
                                refresh_reports(cx);
                                toast::show_success(
                                    if outcome.content_removed {
                                        t("staff:report.toasts.actionCompletedMarked")
                                    } else {
                                        t("staff:report.toasts.alreadyRemoved")
                                    },
                                    cx,
                                );
                            }
                            Err(error) => {
                                toast::show_error(mutualzz_client::rest_message(&error), cx)
                            }
                        }
                    },
                    cx,
                );
            }
            ReportAction::Lockdown => {
                self.actions.locking_down = true;
                spawn_staff_request(
                    async move { rest.staff_report_lockdown(&report_id).await },
                    |reports: &mut Self, result, cx| {
                        reports.actions.locking_down = false;
                        match result {
                            Ok(()) => {
                                refresh_reports(cx);
                                toast::show_success(t("staff:report.toasts.lockdownSuccess"), cx);
                            }
                            Err(error) => {
                                toast::show_error(mutualzz_client::rest_message(&error), cx)
                            }
                        }
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn report_card(&self, report: &Report, cx: &mut Context<Self>) -> AnyElement {
        let reason = report_reason_label(&report.reason);
        let reason_length = reason.len();
        let summary = format!("{reason} · {} {}", report.target_type, report.target_id);
        let details_chat = self.chat.clone();
        let details_id = report.id.clone();
        let action_report_id = report.id.clone();
        let action_page = cx.weak_entity();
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
                            StyledText::new(summary).with_highlights([(
                                0..reason_length,
                                HighlightStyle {
                                    font_weight: Some(FontWeight::BOLD),
                                    ..HighlightStyle::default()
                                },
                            )]),
                        ))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(cx.theme().typography.colors.muted)
                                .child(reported_by_line(report)),
                        ),
                )
                .child(report_status_badge(&report.status, cx)),
        )
        .when_some(report.description.clone(), |card, description| {
            card.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .opacity(DESCRIPTION_OPACITY)
                    .child(description),
            )
        })
        .child(
            div().flex().child(
                Button::new(
                    SharedString::from(format!("staff-report-details-{}", report.id)),
                    t("staff:report.viewDetails"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    navigate_staff(
                        &details_chat,
                        StaffPage::Report(details_id.clone()),
                        window,
                        cx,
                    );
                }),
            ),
        )
        .when(report.is_pending(), |card| {
            card.child(report_actions_row(
                &format!("staff-report-{}", report.id),
                &report.target_type,
                self.actions,
                Rc::new(move |action, _window, cx| {
                    let _ = action_page.update(cx, |reports, cx| {
                        reports.run_action(action_report_id.clone(), action, cx)
                    });
                }),
            ))
        })
        .children(reviewed_by_line(report, cx))
        .into_any_element()
    }
}

impl Render for StaffReports {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = reports_key(&self.filters());
        let pages = query_client::data::<ReportPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |report| &report.id));
        let reports: Vec<Report> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = reports
            .iter()
            .map(|report| self.report_card(report, cx))
            .collect();

        let status_page = cx.weak_entity();
        let type_page = cx.weak_entity();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.reports").into(),
                icon: Some(staff_header_icon(IconName::Warning, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let filters = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .child(
                Select::new(
                    "staff-reports-status",
                    SelectProps::default(),
                    filter_options(
                        &REPORT_STATUSES,
                        "staff:report.anyStatus",
                        report_status_key,
                    ),
                    Some(self.status.clone()),
                )
                .on_change(move |status, _window, cx| {
                    let _ = status_page.update(cx, |reports, cx| reports.set_status(status, cx));
                }),
            )
            .child(
                Select::new(
                    "staff-reports-target-type",
                    SelectProps::default(),
                    filter_options(
                        &REPORT_TARGET_TYPES,
                        "staff:report.anyType",
                        report_target_type_key,
                    ),
                    Some(self.target_type.clone()),
                )
                .on_change(move |target_type, _window, cx| {
                    let _ = type_page
                        .update(cx, |reports, cx| reports.set_target_type(target_type, cx));
                }),
            );

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(filters)
            .when(is_fetching && reports.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-reports-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        action: true,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .when(!is_fetching && reports.is_empty(), |column| {
                column.child(muted_text(t("staff:report.empty"), cx).text_center())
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
                    "staff-reports-load-more",
                    self.fetching_next,
                    cx.listener(move |reports, _event, _window, cx| {
                        reports.fetch_next_page(before.clone(), cx)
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
                staff_scroll_paper("staff-reports-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
