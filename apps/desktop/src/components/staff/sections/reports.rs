use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FontWeight, HighlightStyle, IntoElement, Render, SharedString,
    StyledText, Window, div, prelude::*, px,
};
use mutualzz_client::query::QueryKey;
use mutualzz_client::staff::{Report, ReportsPage, report_target_type_key};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::staff_report_labels::{
    report_reason_label, report_status_badge, reported_by_line,
};
use crate::components::staff::staff_requests::{
    ensure_staff_query, load_staff_page, staff_before_fields,
};
use crate::components::staff::{load_more_button, muted_text, shadowless_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 560.0;
const CARD_RADIUS: f32 = 10.0;
const DESCRIPTION_OPACITY: f32 = 0.85;
const SKELETON_COUNT: usize = 4;
const ERROR_KEY: &str = "staff:report.empty";

pub type OpenReport = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(Debug, Clone)]
pub enum StaffReportTarget {
    User(String),
    Space(String),
}

impl StaffReportTarget {
    fn key(&self) -> QueryKey {
        let (kind, id) = match self {
            StaffReportTarget::User(user_id) => ("user", user_id),
            StaffReportTarget::Space(space_id) => ("space", space_id),
        };
        QueryKey::new([
            "staff-target-reports".to_owned(),
            kind.to_owned(),
            id.clone(),
        ])
    }

    fn fields(&self) -> serde_json::Value {
        match self {
            StaffReportTarget::User(user_id) => serde_json::json!({ "userId": user_id }),
            StaffReportTarget::Space(space_id) => serde_json::json!({ "spaceId": space_id }),
        }
    }
}

pub struct StaffReportsSection {
    target: StaffReportTarget,
    fetching_next: bool,
    open_report: OpenReport,
}

impl StaffReportsSection {
    pub fn new(target: StaffReportTarget, open_report: OpenReport, cx: &mut Context<Self>) -> Self {
        ensure_staff_query::<ReportsPage, _>(
            &target.key(),
            Opcode::StaffReportList,
            target.fields(),
            ERROR_KEY,
            |page| vec![page],
            cx,
        );
        Self {
            target,
            fetching_next: false,
            open_report,
        }
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        load_staff_page::<Self, ReportsPage>(
            self.target.key(),
            Opcode::StaffReportList,
            staff_before_fields(self.target.fields(), Some(&before)),
            ERROR_KEY,
            |section| section.fetching_next = false,
            cx,
        );
    }

    fn report_card(&self, report: &Report, cx: &Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let reason = report_reason_label(&report.reason);
        let reason_length = reason.len();
        let title = format!(
            "{reason} · {}",
            t(&report_target_type_key(&report.target_type))
        );
        let open_report = self.open_report.clone();
        let report_id = report.id.clone();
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
                                .text_color(muted)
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
                    SharedString::from(format!("staff-target-report-{}", report.id)),
                    t("staff:report.viewDetails"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| open_report(report_id.clone(), window, cx)),
            ),
        )
        .into_any_element()
    }
}

impl Render for StaffReportsSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.target.key();
        let pages = query_client::data::<Vec<ReportsPage>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&key, cx);
        let next_before = pages.last().and_then(ReportsPage::next_before);
        let reports: Vec<Report> = pages.into_iter().flat_map(|page| page.reports).collect();
        if reports.is_empty() {
            return if state.is_fetching {
                list_skeleton(
                    "staff-target-reports-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps::default(),
                    cx,
                )
                .into_any_element()
            } else {
                muted_text(
                    state
                        .error
                        .clone()
                        .unwrap_or_else(|| t("staff:report.empty")),
                    cx,
                )
                .into_any_element()
            };
        }
        let cards: Vec<AnyElement> = reports
            .iter()
            .map(|report| self.report_card(report, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .max_w(px(CONTENT_MAX_WIDTH))
            .children(cards)
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-target-reports-load-more",
                    self.fetching_next,
                    cx.listener(move |section, _event, _window, cx| {
                        section.fetch_next_page(before.clone(), cx)
                    }),
                ))
            })
            .into_any_element()
    }
}
