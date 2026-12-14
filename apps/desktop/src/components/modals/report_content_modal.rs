use gpui::{Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, PaperProps, Select, SelectOption, SelectProps,
    StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_WIDTH_FRACTION: f32 = 0.25;
const DESCRIPTION_ROWS: usize = 3;
const REPORT_REASONS: [(&str, &str); 10] = [
    ("spam", "common:report.reasons.spam"),
    ("harassment", "common:report.reasons.harassment"),
    ("hate_speech", "common:report.reasons.hate_speech"),
    ("nsfw", "common:report.reasons.nsfw"),
    ("self_harm", "common:report.reasons.self_harm"),
    ("impersonation", "common:report.reasons.impersonation"),
    ("misinformation", "common:report.reasons.misinformation"),
    ("copyright", "common:report.reasons.copyright"),
    ("child_safety", "common:report.reasons.child_safety"),
    ("other", "common:report.reasons.other"),
];

pub struct ReportClosed;

pub struct ReportContentModal {
    target_type: &'static str,
    target_id: String,
    content_label: SharedString,
    reason: SharedString,
    description: Entity<InputState>,
    pending: bool,
    rest: RestClient,
}

impl EventEmitter<ReportClosed> for ReportContentModal {}

impl ReportContentModal {
    pub fn new(
        target_type: &'static str,
        target_id: String,
        content_label: impl Into<SharedString>,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        let description = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(DESCRIPTION_ROWS, None)
                .with_placeholder(t("common:report.detailsPlaceholder"))
        });
        Self {
            target_type,
            target_id,
            content_label: content_label.into(),
            reason: "spam".into(),
            description,
            pending: false,
            rest,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let target_type = self.target_type;
        let target_id = self.target_id.clone();
        let reason = self.reason.to_string();
        let description = self.description.read(cx).text().trim().to_owned();
        let request = Tokio::spawn_result(cx, async move {
            rest.create_report(target_type, &target_id, &reason, &description)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(()) => {
                        crate::components::toast::show_success(t("common:report.success"), cx);
                        cx.emit(ReportClosed);
                    }
                    Err(error) => crate::components::toast::show_error(error.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ReportContentModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION;
        let secondary = cx.theme().typography.colors.secondary;
        let pending = self.pending;
        let reason_modal = cx.entity();
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(1.25))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(t_args(
                    "common:report.title",
                    &[("label", &self.content_label)],
                )),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(secondary)
                .child(t("common:report.description")),
        )
        .child(
            Select::new(
                "report-reason",
                SelectProps::default(),
                REPORT_REASONS
                    .iter()
                    .map(|(value, label)| SelectOption {
                        value: (*value).into(),
                        label: t(label).into(),
                        variant: None,
                        content: None,
                    })
                    .collect(),
                Some(self.reason.clone()),
            )
            .on_change(move |value, _window, cx| {
                reason_modal.update(cx, |modal, cx| {
                    modal.reason = value;
                    cx.notify();
                });
            }),
        )
        .child(Textarea::new(
            "report-description",
            &self.description,
            TextareaProps::default(),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "report-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|_modal, _event, _window, cx| cx.emit(ReportClosed))),
                )
                .child(
                    Button::new(
                        "report-submit",
                        t("common:report.submit"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.submit(cx))),
                ),
        )
    }
}
