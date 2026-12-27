use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use mutualzz_client::status::{
    MonitorHistory, MonitorStatus, StatusMonitor, format_uptime, monitor_name_key,
    monitor_status_tone,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::tone_color;
use super::uptime_bars::uptime_bars;

pub fn status_monitor_row(
    monitor: &StatusMonitor,
    history: Option<&MonitorHistory>,
    days: u32,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let name = monitor_name_key(&monitor.id).map_or_else(|| monitor.name.clone(), t);
    let uptime = history.and_then(|history| history.uptime).map(|uptime| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t_args(
                "common:statusPage.uptime",
                &[("uptime", &format_uptime(uptime))],
            ))
    });
    let latency = monitor
        .latency_ms
        .filter(|_| monitor.status == MonitorStatus::Up)
        .map(|latency| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t_args(
                    "common:statusPage.latency",
                    &[("latency", &latency.to_string())],
                ))
        });
    let daily = history
        .map(|history| history.daily.as_slice())
        .unwrap_or(&[]);
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .flex_1()
                        .gap(theme_spacing(1.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::BOLD)
                                .child(name),
                        )
                        .children(uptime),
                )
                .children(latency)
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::BOLD)
                        .text_color(tone_color(monitor_status_tone(monitor.status), cx))
                        .child(t(monitor.status.label_key())),
                ),
        )
        .child(uptime_bars(&monitor.id, daily, days, cx))
        .into_any_element()
}
