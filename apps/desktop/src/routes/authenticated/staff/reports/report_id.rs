use std::rc::Rc;

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Render, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{ReportDetail, StaffPage};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::{ReportAction, ReportActionState, report_actions_row};
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_report_content::staff_report_content;
use crate::components::staff::staff_report_labels::{
    report_reason_label, report_status_badge, reported_by_line, reviewed_by_line,
};
use crate::components::staff::staff_report_safety_actions::{
    ReportSafetyAction, staff_report_safety_actions,
};
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{shadowless_paper, spawn_staff_request};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 12.0;
const NOTES_RADIUS: f32 = 8.0;
const BACK_ICON_SIZE: f32 = 16.0;
const SKELETON_COUNT: usize = 3;
const SKELETON_LINES: usize = 3;

fn report_key(report_id: &str) -> QueryKey {
    QueryKey::new(["staff-report".to_owned(), report_id.to_owned()])
}

pub struct StaffReportDetail {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    report_id: String,
    actions: ReportActionState,
    safety_busy: bool,
}

impl StaffReportDetail {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        report_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_report_id = report_id.clone();
        query_client::ensure(
            &report_key(&report_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let report_id = fetch_report_id.clone();
                async move { rest.staff_report(&report_id).await }
            },
            cx,
        );
        Self {
            chat,
            rest,
            report_id,
            actions: ReportActionState::default(),
            safety_busy: false,
        }
    }

    pub fn report_id(&self) -> &str {
        &self.report_id
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        query_client::invalidate(&["staff-report", &self.report_id], cx);
        query_client::invalidate(&["staff-reports"], cx);
        invalidate_queue_counts(cx);
    }

    fn run_action(&mut self, action: ReportAction, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let report_id = self.report_id.clone();
        match action {
            ReportAction::SetStatus(status) => {
                self.actions.updating_status = true;
                spawn_staff_request(
                    async move { rest.staff_update_report_status(&report_id, status).await },
                    |detail: &mut Self, result, cx| {
                        detail.actions.updating_status = false;
                        match result {
                            Ok(()) => detail.refresh(cx),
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
                    |detail: &mut Self, result, cx| {
                        detail.actions.taking_down = false;
                        match result {
                            Ok(_outcome) => {
                                detail.refresh(cx);
                                toast::show_success(t("staff:report.toasts.actionCompleted"), cx);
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
                    |detail: &mut Self, result, cx| {
                        detail.actions.locking_down = false;
                        match result {
                            Ok(()) => {
                                detail.refresh(cx);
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

    fn run_safety_action(&mut self, action: ReportSafetyAction, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let report_id = self.report_id.clone();
        self.safety_busy = true;
        let success_key = match action {
            ReportSafetyAction::SetNsfw { .. } => "staff:report.safety.nsfwUpdated",
            ReportSafetyAction::RemoveMedia(_) => "staff:report.safety.mediaRemoved",
        };
        spawn_staff_request(
            async move {
                match action {
                    ReportSafetyAction::SetNsfw { nsfw, locked } => {
                        rest.staff_report_set_nsfw(&report_id, nsfw, locked).await
                    }
                    ReportSafetyAction::RemoveMedia(removal) => {
                        rest.staff_report_remove_media(&report_id, &removal).await
                    }
                }
            },
            move |detail: &mut Self, result, cx| {
                detail.safety_busy = false;
                match result {
                    Ok(()) => {
                        query_client::invalidate(&["staff-report", &detail.report_id], cx);
                        toast::show_success(t(success_key), cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
        cx.notify();
    }

    fn report_card(
        &self,
        detail: &ReportDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let report = &detail.report;
        let muted = cx.theme().typography.colors.muted;
        let reported_message_id =
            (report.target_type == "message").then_some(report.target_id.as_str());
        let user_chat = self.chat.clone();
        let user_id = report.target_id.clone();
        let space_chat = self.chat.clone();
        let space_id = report.target_id.clone();
        let action_page = cx.weak_entity();
        let safety_page = cx.weak_entity();
        let safety_actions = staff_report_safety_actions(
            &detail.content,
            self.safety_busy,
            Rc::new(move |action, _window, cx| {
                let _ = safety_page.update(cx, |detail, cx| detail.run_safety_action(action, cx));
            }),
            cx,
        );
        shadowless_paper(
            PaperProps {
                variant: PaperVariant::Soft,
                elevation: paper::embossed(1, 0),
                ..PaperProps::default()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(2.0))
        .flex_col()
        .gap(theme_spacing(1.25))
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
                        .gap(theme_spacing(0.25))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::TitleSm)
                                .font_weight(FontWeight::BOLD)
                                .child(report_reason_label(&report.reason)),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(format!("{} · {}", report.target_type, report.target_id)),
                        )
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
                shadowless_paper(
                    PaperProps {
                        variant: PaperVariant::Outlined,
                        ..paper::default_props()
                    },
                    cx,
                )
                .rounded(px(NOTES_RADIUS))
                .p(theme_spacing(1.25))
                .flex_col()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t("staff:report.reporterNotes")),
                )
                .child(div().typography(TypographyLevel::BodySm).child(description)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t("staff:report.reportedContent")),
                )
                .children(staff_report_content(
                    &detail.content,
                    reported_message_id,
                    &self.rest,
                    window,
                    cx,
                )),
        )
        .children(safety_actions)
        .when(report.target_type == "user", |card| {
            card.child(
                div().flex().child(
                    Button::new(
                        "staff-report-open-user",
                        t("staff:report.openUserPanel"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            variant: Variant::Soft,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        navigate_staff(&user_chat, StaffPage::User(user_id.clone()), window, cx);
                    }),
                ),
            )
        })
        .when(report.target_type == "space", |card| {
            card.child(
                div().flex().child(
                    Button::new(
                        "staff-report-open-space",
                        t("staff:report.openSpacePanel"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            variant: Variant::Soft,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        navigate_staff(&space_chat, StaffPage::Space(space_id.clone()), window, cx);
                    }),
                ),
            )
        })
        .when(report.is_pending(), |card| {
            card.child(report_actions_row(
                "staff-report-detail",
                &report.target_type,
                self.actions,
                Rc::new(move |action, _window, cx| {
                    let _ = action_page.update(cx, |detail, cx| detail.run_action(action, cx));
                }),
            ))
        })
        .children(reviewed_by_line(report, cx))
        .into_any_element()
    }
}

impl Render for StaffReportDetail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = report_key(&self.report_id);
        let state = query_client::state(&key, cx);
        let detail = query_client::data::<ReportDetail>(&key, cx).cloned();
        let danger = cx.theme().colors.danger;

        let reports_chat = self.chat.clone();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.reportDetails").into(),
                icon: Some(staff_header_icon(IconName::Warning, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let card = detail
            .as_ref()
            .map(|detail| self.report_card(detail, window, cx));
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div().flex().child(
                    Button::new(
                        "staff-report-back",
                        t("staff:report.backToReports"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            color: Color::Neutral.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ArrowLeft).size(px(BACK_ICON_SIZE)))
                    .on_click(move |_event, window, cx| {
                        navigate_staff(&reports_chat, StaffPage::Reports, window, cx);
                    }),
                ),
            )
            .when(state.is_loading(), |column| {
                column.child(list_skeleton(
                    "staff-report-skeleton",
                    mutualzz_i18n::t("staff:report.loadingReport"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        leading: ListRowSkeletonLeading::Avatar,
                        lines: SKELETON_LINES,
                        action: false,
                    },
                    cx,
                ))
            })
            .when_some(
                state.error.clone().filter(|_| !state.is_fetching),
                |column, error| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error),
                    )
                },
            )
            .children(card);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-report-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
