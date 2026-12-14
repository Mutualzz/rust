use gpui::{App, Div, FontWeight, div, prelude::*};
use mutualzz_client::staff::{ChildSafetyIncident, child_safety_status_key};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, resolve_color, theme_spacing};

use crate::components::staff::staff_report_labels::staff_status_badge;

fn child_safety_status_color(status: &str) -> Color {
    match status {
        "pending" => Color::Warning,
        "submitted" => Color::Success,
        "failed" => Color::Danger,
        _ => Color::Neutral,
    }
}

fn flag_label(label: String, color: gpui::Hsla) -> Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(label)
}

pub fn child_safety_badges(incident: &ChildSafetyIncident, cx: &App) -> Div {
    let muted = cx.theme().typography.colors.muted;
    let primary = resolve_color(ColorValue::Theme(Color::Primary), cx.theme());
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(1.0))
        .when(incident.is_test, |row| {
            row.child(flag_label(t("staff:childSafety.testBadge"), muted))
        })
        .when(incident.legal_hold, |row| {
            row.child(flag_label(t("staff:childSafety.legalHoldBadge"), primary))
        })
        .when(incident.purged_at.is_some(), |row| {
            row.child(flag_label(t("staff:childSafety.purgedBadge"), muted))
        })
        .child(staff_status_badge(
            t(&child_safety_status_key(&incident.ncmec_status)),
            child_safety_status_color(&incident.ncmec_status),
            cx,
        ))
}
