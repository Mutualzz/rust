use std::time::Duration;

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Render, Task, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_client::status::{
    DEFAULT_HISTORY_DAYS, HISTORY_REFRESH, HistoryResponse, IncidentsResponse, OverallStatus,
    STATUS_REFRESH, StatusResponse, fetch_history, fetch_incidents, fetch_status, group_label_key,
    history_query_key, incidents_query_key, overall_status_tone, status_query_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, CircularProgress, CircularProgressProps, DividerProps, StyledTypography, divider,
};
use mutualzz_ui_core::{Breakpoint, TypographyLevel, breakpoint_for_width, theme_spacing};

use super::incident_card::incident_card;
use super::status_monitor_row::status_monitor_row;
use super::{accent_card, maintenance_window_text, section_label, status_card, tone_color};
use crate::components::logo::logo;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 760.0;
const LOGO_SIZE: f32 = 48.0;
const OVERALL_ICON_SIZE: f32 = 32.0;
const UNREACHABLE_ICON_SIZE: f32 = 40.0;
const UPCOMING_ICON_SIZE: f32 = 18.0;

pub fn ensure_status_queries(cx: &mut App) {
    query_client::ensure(
        &status_query_key(),
        QueryOptions::default(),
        fetch_status,
        cx,
    );
    query_client::ensure(
        &incidents_query_key(),
        QueryOptions::default(),
        fetch_incidents,
        cx,
    );
}

fn refresh_every<Owner: 'static>(
    keys: Vec<QueryKey>,
    interval: Duration,
    cx: &mut Context<Owner>,
) -> Task<()> {
    cx.spawn(async move |owner, cx| {
        loop {
            cx.background_executor().timer(interval).await;
            let alive = owner
                .update(cx, |_owner, cx| {
                    for key in &keys {
                        query_client::refetch(key, cx);
                    }
                })
                .is_ok();
            if !alive {
                break;
            }
        }
    })
}

pub fn status_refresh_task<Owner: 'static>(cx: &mut Context<Owner>) -> Task<()> {
    refresh_every(
        vec![status_query_key(), incidents_query_key()],
        STATUS_REFRESH,
        cx,
    )
}

pub fn refresh_status_queries(cx: &mut App) {
    query_client::invalidate(&[mutualzz_client::status::STATUS_QUERY_PREFIX], cx);
}

pub struct StatusPage {
    _status_refresh: Task<()>,
    _history_refresh: Task<()>,
}

impl StatusPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        ensure_status_queries(cx);
        query_client::ensure(
            &history_query_key(),
            QueryOptions::default(),
            fetch_history,
            cx,
        );
        Self {
            _status_refresh: status_refresh_task(cx),
            _history_refresh: refresh_every(vec![history_query_key()], HISTORY_REFRESH, cx),
        }
    }

    fn overall_icon(status: OverallStatus) -> IconName {
        match status {
            OverallStatus::Operational => IconName::CheckCircle,
            OverallStatus::Degraded => IconName::WarningCircle,
            OverallStatus::Outage => IconName::XCircle,
            OverallStatus::Maintenance => IconName::Wrench,
        }
    }

    fn unreachable(&self, cx: &App) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        status_card(cx)
            .items_center()
            .py(theme_spacing(6.0))
            .px(theme_spacing(4.0))
            .gap(theme_spacing(2.0))
            .child(
                Icon::new(IconName::WifiSlash)
                    .size(px(UNREACHABLE_ICON_SIZE))
                    .text_color(muted),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyLg)
                    .font_weight(FontWeight::BOLD)
                    .child(t("common:statusPage.unreachable")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .text_center()
                    .child(t("common:statusPage.unreachableBody")),
            )
            .into_any_element()
    }

    fn content(&self, data: &StatusResponse, cx: &App) -> Vec<AnyElement> {
        let muted = cx.theme().typography.colors.muted;
        let history = query_client::data::<HistoryResponse>(&history_query_key(), cx);
        let incidents = query_client::data::<IncidentsResponse>(&incidents_query_key(), cx);
        let days = history.map_or(DEFAULT_HISTORY_DAYS, |history| history.days);
        let monitors = data.all_monitors();
        let overall_color = tone_color(overall_status_tone(data.status), cx);
        let mut children = Vec::new();

        children.push(
            accent_card(overall_color, cx)
                .flex_row()
                .items_center()
                .py(theme_spacing(3.0))
                .gap(theme_spacing(3.0))
                .child(
                    Icon::new(Self::overall_icon(data.status))
                        .weight(Weight::Fill)
                        .size(px(OVERALL_ICON_SIZE))
                        .text_color(overall_color),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::TitleMd)
                                .font_weight(FontWeight::BOLD)
                                .child(t(data.status.label_key())),
                        )
                        .children(
                            data.maintenance
                                .as_ref()
                                .map(|window| maintenance_window_text(window, cx)),
                        ),
                )
                .into_any_element(),
        );

        children.extend(
            data.incidents
                .iter()
                .map(|incident| incident_card(incident, &monitors, None, None, cx)),
        );

        if !data.upcoming_maintenance.is_empty() {
            children.push(
                status_card(cx)
                    .gap(theme_spacing(1.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(
                                Icon::new(IconName::Wrench)
                                    .size(px(UPCOMING_ICON_SIZE))
                                    .text_color(cx.theme().colors.info),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("common:statusPage.upcoming")),
                            ),
                    )
                    .children(
                        data.upcoming_maintenance
                            .iter()
                            .map(|window| maintenance_window_text(window, cx)),
                    )
                    .into_any_element(),
            );
        }

        for group in &data.groups {
            let label = group_label_key(&group.id).map_or_else(|| group.id.clone(), t);
            let rows = group
                .monitors
                .iter()
                .enumerate()
                .flat_map(|(index, monitor)| {
                    let separator = (index > 0)
                        .then(|| divider(DividerProps::default(), cx).into_any_element());
                    let monitor_history = history.and_then(|history| {
                        history.monitors.iter().find(|entry| entry.id == monitor.id)
                    });
                    separator
                        .into_iter()
                        .chain(std::iter::once(status_monitor_row(
                            monitor,
                            monitor_history,
                            days,
                            cx,
                        )))
                })
                .collect::<Vec<_>>();
            children.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(section_label(label, cx))
                    .child(status_card(cx).gap(theme_spacing(3.0)).children(rows))
                    .into_any_element(),
            );
        }

        if let Some(incidents) = incidents {
            let past: Vec<AnyElement> = incidents
                .incidents
                .iter()
                .filter(|incident| incident.is_resolved())
                .map(|incident| incident_card(incident, &monitors, None, None, cx))
                .collect();
            let empty = past.is_empty().then(|| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t_args(
                        "common:statusPage.noPastIncidents",
                        &[("days", &incidents.days.to_string())],
                    ))
            });
            children.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(section_label(t("common:statusPage.pastIncidents"), cx))
                    .children(empty)
                    .children(past)
                    .into_any_element(),
            );
        }

        children
    }
}

impl Render for StatusPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let muted = cx.theme().typography.colors.muted;
        let state = query_client::state(&status_query_key(), cx);
        let data = query_client::data::<StatusResponse>(&status_query_key(), cx).cloned();
        let updated = data
            .as_ref()
            .and_then(|data| data.updated_at)
            .map(|updated_at| {
                let now_ms = chrono::Utc::now().timestamp_millis();
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t_args(
                        "common:statusPage.updated",
                        &[("time", &relative_time_from_now(updated_at, now_ms))],
                    ))
            });
        let body: Vec<AnyElement> = match &data {
            Some(data) => self.content(data, cx),
            None if state.error.is_none() => vec![
                div()
                    .flex()
                    .flex_row()
                    .justify_center()
                    .py(theme_spacing(8.0))
                    .child(CircularProgress::new(
                        "status-page-loading",
                        CircularProgressProps::default(),
                    ))
                    .into_any_element(),
            ],
            None => vec![self.unreachable(cx)],
        };

        div()
            .id("status-page")
            .flex()
            .flex_col()
            .items_center()
            .size_full()
            .px(theme_spacing(3.0))
            .py(theme_spacing(if breakpoint == Breakpoint::Xs {
                4.0
            } else {
                8.0
            }))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w_full()
                    .max_w(px(CONTENT_MAX_WIDTH))
                    .gap(theme_spacing(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(3.0))
                            .child(logo(cx).size(px(LOGO_SIZE)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.5))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::H5)
                                            .font_weight(FontWeight::BOLD)
                                            .child(t("common:statusPage.title")),
                                    )
                                    .children(updated),
                            ),
                    )
                    .children(body),
            )
    }
}
