use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{Result, bail};
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::query::QueryKey;

const DEFAULT_STATUS_API_URL: &str = "https://status-api.mutualzz.com";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub const STATUS_QUERY_PREFIX: &str = "status-page";
pub const STATUS_REFRESH: Duration = Duration::from_secs(30);
pub const HISTORY_REFRESH: Duration = Duration::from_secs(5 * 60);
pub const DEFAULT_HISTORY_DAYS: u32 = 90;
pub const DEFAULT_RECENT_INCIDENT_DAYS: u32 = 14;
pub const MAINTENANCE_DEFAULT_MINUTES: &str = "15";
pub const MAINTENANCE_MAX_MINUTES: u32 = 1440;
pub const INCIDENT_TITLE_MAX_LENGTH: usize = 120;
pub const INCIDENT_MESSAGE_MAX_LENGTH: usize = 2000;
pub const MAINTENANCE_REASON_MAX_LENGTH: usize = 200;

static STATUS_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(crate::rest::USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .unwrap_or_default()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverallStatus {
    Operational,
    Degraded,
    Outage,
    Maintenance,
}

impl OverallStatus {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Operational => "common:statusPage.overall.operational",
            Self::Degraded => "common:statusPage.overall.degraded",
            Self::Outage => "common:statusPage.overall.outage",
            Self::Maintenance => "common:statusPage.overall.maintenance",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonitorStatus {
    Up,
    Down,
    Maintenance,
    #[serde(other)]
    Unknown,
}

impl MonitorStatus {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Up => "common:statusPage.monitorStatus.up",
            Self::Down => "common:statusPage.monitorStatus.down",
            Self::Maintenance => "common:statusPage.monitorStatus.maintenance",
            Self::Unknown => "common:statusPage.monitorStatus.unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IncidentStatus {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
}

pub const INCIDENT_STATUSES: [IncidentStatus; 4] = [
    IncidentStatus::Investigating,
    IncidentStatus::Identified,
    IncidentStatus::Monitoring,
    IncidentStatus::Resolved,
];

pub const OPEN_INCIDENT_STATUSES: [IncidentStatus; 3] = [
    IncidentStatus::Investigating,
    IncidentStatus::Identified,
    IncidentStatus::Monitoring,
];

impl IncidentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Investigating => "investigating",
            Self::Identified => "identified",
            Self::Monitoring => "monitoring",
            Self::Resolved => "resolved",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        INCIDENT_STATUSES
            .into_iter()
            .find(|status| status.as_str() == value)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Investigating => "common:statusPage.incidentStatus.investigating",
            Self::Identified => "common:statusPage.incidentStatus.identified",
            Self::Monitoring => "common:statusPage.incidentStatus.monitoring",
            Self::Resolved => "common:statusPage.incidentStatus.resolved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IncidentImpact {
    Minor,
    Major,
}

pub const INCIDENT_IMPACTS: [IncidentImpact; 2] = [IncidentImpact::Minor, IncidentImpact::Major];

impl IncidentImpact {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        INCIDENT_IMPACTS
            .into_iter()
            .find(|impact| impact.as_str() == value)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Minor => "common:statusPage.impact.minor",
            Self::Major => "common:statusPage.impact.major",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusMaintenance {
    pub starts_at: i64,
    pub ends_at: i64,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncidentUpdate {
    pub id: i64,
    pub status: IncidentStatus,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incident {
    pub id: i64,
    pub title: String,
    pub impact: IncidentImpact,
    pub status: IncidentStatus,
    #[serde(default)]
    pub monitor_ids: Vec<String>,
    pub resolved_at: Option<i64>,
    #[serde(default)]
    pub updates: Vec<IncidentUpdate>,
}

impl Incident {
    pub fn is_resolved(&self) -> bool {
        self.resolved_at.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct IncidentsResponse {
    pub days: u32,
    pub incidents: Vec<Incident>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusMonitor {
    pub id: String,
    pub name: String,
    pub status: MonitorStatus,
    pub latency_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MonitorGroup {
    pub id: String,
    pub monitors: Vec<StatusMonitor>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub status: OverallStatus,
    pub updated_at: Option<i64>,
    pub maintenance: Option<StatusMaintenance>,
    #[serde(default)]
    pub upcoming_maintenance: Vec<StatusMaintenance>,
    #[serde(default)]
    pub incidents: Vec<Incident>,
    #[serde(default)]
    pub groups: Vec<MonitorGroup>,
}

impl StatusResponse {
    pub fn all_monitors(&self) -> Vec<StatusMonitor> {
        self.groups
            .iter()
            .flat_map(|group| group.monitors.iter().cloned())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUptime {
    pub day: String,
    pub uptime: Option<f64>,
    pub latency_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MonitorHistory {
    pub id: String,
    pub uptime: Option<f64>,
    #[serde(default)]
    pub daily: Vec<DailyUptime>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HistoryResponse {
    pub days: u32,
    pub monitors: Vec<MonitorHistory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Success,
    Warning,
    Danger,
    Info,
    Muted,
}

pub fn status_query_key() -> QueryKey {
    QueryKey::new([STATUS_QUERY_PREFIX, "status"])
}

pub fn history_query_key() -> QueryKey {
    QueryKey::new([STATUS_QUERY_PREFIX, "history"])
}

pub fn incidents_query_key() -> QueryKey {
    QueryKey::new([STATUS_QUERY_PREFIX, "incidents"])
}

fn status_api_url() -> &'static str {
    option_env!("MUTUALZZ_STATUS_API_URL").unwrap_or(DEFAULT_STATUS_API_URL)
}

async fn fetch_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    let response = STATUS_CLIENT
        .get(format!("{}{path}", status_api_url()))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        bail!("Status API answered {}", status.as_u16());
    }
    Ok(response.json().await?)
}

pub async fn fetch_status() -> Result<StatusResponse> {
    fetch_json("/api/status").await
}

pub async fn fetch_history() -> Result<HistoryResponse> {
    fetch_json("/api/history").await
}

pub async fn fetch_incidents() -> Result<IncidentsResponse> {
    fetch_json("/api/incidents").await
}

pub fn monitor_name_key(monitor_id: &str) -> Option<&'static str> {
    match monitor_id {
        "app" => Some("common:statusPage.monitors.app"),
        "api" => Some("common:statusPage.monitors.api"),
        "gateway" => Some("common:statusPage.monitors.gateway"),
        "gateway-websocket" => Some("common:statusPage.monitors.gatewayWebsocket"),
        "processes" => Some("common:statusPage.monitors.processes"),
        "cdn" => Some("common:statusPage.monitors.cdn"),
        "voice" => Some("common:statusPage.monitors.voice"),
        "bridge" => Some("common:statusPage.monitors.bridge"),
        "updates" => Some("common:statusPage.monitors.updates"),
        "git" => Some("common:statusPage.monitors.git"),
        "certificates" => Some("common:statusPage.monitors.certificates"),
        _ => None,
    }
}

pub fn monitor_display_name(monitor_id: &str, monitors: &[StatusMonitor]) -> String {
    if let Some(key) = monitor_name_key(monitor_id) {
        return mutualzz_i18n::t(key);
    }
    monitors
        .iter()
        .find(|monitor| monitor.id == monitor_id)
        .map_or_else(|| monitor_id.to_owned(), |monitor| monitor.name.clone())
}

pub fn group_label_key(group_id: &str) -> Option<&'static str> {
    match group_id {
        "core" => Some("common:statusPage.groups.core"),
        "media" => Some("common:statusPage.groups.media"),
        "other" => Some("common:statusPage.groups.other"),
        _ => None,
    }
}

pub fn format_uptime(uptime: f64) -> String {
    if uptime >= 1.0 {
        return "100%".to_owned();
    }
    format!("{:.2}%", (uptime * 10000.0).floor() / 100.0)
}

pub fn uptime_tone(uptime: Option<f64>) -> Option<StatusTone> {
    let uptime = uptime?;
    Some(if uptime >= 0.999 {
        StatusTone::Success
    } else if uptime >= 0.95 {
        StatusTone::Warning
    } else {
        StatusTone::Danger
    })
}

pub fn monitor_status_tone(status: MonitorStatus) -> StatusTone {
    match status {
        MonitorStatus::Up => StatusTone::Success,
        MonitorStatus::Down => StatusTone::Danger,
        MonitorStatus::Maintenance => StatusTone::Info,
        MonitorStatus::Unknown => StatusTone::Muted,
    }
}

pub fn overall_status_tone(status: OverallStatus) -> StatusTone {
    match status {
        OverallStatus::Operational => StatusTone::Success,
        OverallStatus::Degraded => StatusTone::Warning,
        OverallStatus::Outage => StatusTone::Danger,
        OverallStatus::Maintenance => StatusTone::Info,
    }
}

pub fn incident_tone(incident: &Incident) -> StatusTone {
    if incident.is_resolved() {
        return StatusTone::Success;
    }
    match incident.impact {
        IncidentImpact::Major => StatusTone::Danger,
        IncidentImpact::Minor => StatusTone::Warning,
    }
}

pub fn last_days(days: u32, now_ms: i64) -> Vec<String> {
    (0..i64::from(days))
        .map(|index| {
            let timestamp = now_ms - (i64::from(days) - 1 - index) * DAY_MS;
            Utc.timestamp_millis_opt(timestamp)
                .single()
                .map(|time| time.format("%Y-%m-%d").to_string())
                .unwrap_or_default()
        })
        .collect()
}

pub fn uptime_slots(daily: &[DailyUptime], days: u32, now_ms: i64) -> Vec<DailyUptime> {
    last_days(days, now_ms)
        .into_iter()
        .map(|day| {
            daily
                .iter()
                .find(|entry| entry.day == day)
                .cloned()
                .unwrap_or(DailyUptime {
                    day,
                    uptime: None,
                    latency_ms: None,
                })
        })
        .collect()
}

fn local_time(timestamp_ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(timestamp_ms).single()
}

pub fn format_status_time(format: &str, timestamp_ms: i64) -> String {
    local_time(timestamp_ms)
        .map(|time| crate::date_format::format_date(format, &time))
        .unwrap_or_default()
}

pub fn format_window_time(timestamp_ms: i64) -> String {
    format_status_time("MMM D, h:mm A", timestamp_ms)
}

pub fn format_status_day(day: &str) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|date| crate::date_format::format_naive_date("MMM D, YYYY", date))
        .unwrap_or_else(|_| day.to_owned())
}

pub fn parse_maintenance_minutes(value: &str) -> Option<u32> {
    value
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|minutes| (1..=MAINTENANCE_MAX_MINUTES).contains(minutes))
}

#[derive(Debug, Clone, Serialize)]
pub struct MaintenanceRequest {
    pub minutes: u32,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncidentRequest {
    pub title: String,
    pub impact: IncidentImpact,
    pub status: IncidentStatus,
    pub body: String,
    pub monitor_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IncidentUpdateRequest {
    pub status: IncidentStatus,
    pub body: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_is_floored_to_two_decimals() {
        assert_eq!(format_uptime(1.0), "100%");
        assert_eq!(format_uptime(0.99999), "99.99%");
        assert_eq!(format_uptime(0.95), "95.00%");
    }

    #[test]
    fn last_days_ends_today_in_utc() {
        let now = Utc
            .with_ymd_and_hms(2026, 12, 20, 1, 0, 0)
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            last_days(3, now),
            vec!["2026-12-18", "2026-12-19", "2026-12-20"]
        );
    }

    #[test]
    fn missing_days_become_empty_slots() {
        let now = Utc
            .with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
            .unwrap()
            .timestamp_millis();
        let daily = vec![DailyUptime {
            day: "2026-12-19".to_owned(),
            uptime: Some(0.5),
            latency_ms: Some(40),
        }];
        let slots = uptime_slots(&daily, 2, now);
        assert_eq!(slots[0].uptime, Some(0.5));
        assert_eq!(slots[1].day, "2026-12-20");
        assert_eq!(slots[1].uptime, None);
    }

    #[test]
    fn maintenance_minutes_must_be_a_whole_number_in_range() {
        assert_eq!(parse_maintenance_minutes("15"), Some(15));
        assert_eq!(parse_maintenance_minutes("0"), None);
        assert_eq!(parse_maintenance_minutes("1441"), None);
        assert_eq!(parse_maintenance_minutes("1.5"), None);
    }

    #[test]
    fn status_response_decodes_the_wire_shape() {
        let json = r#"{"status":"degraded","updatedAt":1,"maintenance":null,"upcomingMaintenance":[{"startsAt":1,"endsAt":2,"reason":null}],"incidents":[],"groups":[{"id":"core","monitors":[{"id":"api","name":"API","status":"up","since":null,"latencyMs":12},{"id":"x","name":"X","status":"weird","since":null,"latencyMs":null}]}]}"#;
        let response: StatusResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.status, OverallStatus::Degraded);
        let monitors = response.all_monitors();
        assert_eq!(monitors[1].status, MonitorStatus::Unknown);
        assert_eq!(monitors[0].latency_ms, Some(12));
    }
}
