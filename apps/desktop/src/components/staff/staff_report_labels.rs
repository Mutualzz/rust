use gpui::{App, Div, FontWeight, div, prelude::*};
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, Report, format_staff_date, report_reason_key, report_status_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, resolve_color};

pub fn staff_report_status_color(status: &str) -> Color {
    match status {
        "pending" => Color::Warning,
        "reviewed" => Color::Success,
        "actioned" => Color::Danger,
        _ => Color::Neutral,
    }
}

pub fn report_reason_label(reason: &str) -> String {
    report_reason_key(reason).map_or_else(|| reason.to_owned(), t)
}

pub fn staff_status_badge(label: String, color: Color, cx: &App) -> Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .font_weight(FontWeight::BOLD)
        .text_color(resolve_color(ColorValue::Theme(color), cx.theme()))
        .child(label.to_uppercase())
}

pub fn report_status_badge(status: &str, cx: &App) -> Div {
    staff_status_badge(
        t(&report_status_key(status)),
        staff_report_status_color(status),
        cx,
    )
}

pub fn reported_by_line(report: &Report) -> String {
    format!(
        "{} · {}",
        t_args(
            "staff:report.reportedBy",
            &[("name", &report.reporter.display_name())]
        ),
        format_staff_date(&report.created_at, DATE_TIME_FORMAT)
    )
}

pub fn reviewed_by_line(report: &Report, cx: &App) -> Option<Div> {
    if report.is_pending() {
        return None;
    }
    let reviewer = report.reviewed_by.as_ref()?;
    let mut text = t_args(
        "staff:report.reviewedBy",
        &[
            ("status", &t(&report_status_key(&report.status))),
            ("name", &reviewer.display_name()),
        ],
    );
    if let Some(reviewed_at) = &report.reviewed_at {
        text.push_str(" · ");
        text.push_str(&format_staff_date(reviewed_at, DATE_TIME_FORMAT));
    }
    Some(
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(cx.theme().typography.colors.muted)
            .child(text),
    )
}
