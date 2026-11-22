use mutualzz_i18n::RelativeUnit;
use std::collections::HashSet;

use serde::Deserialize;

use crate::presence::{PresenceActivity, format_track_clock};

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentActivity {
    #[serde(rename = "type")]
    pub activity_type: String,
    pub name: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub assets: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub started_at: Option<i64>,
    pub ended_at: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RecentActivities {
    #[serde(default)]
    pub activities: Vec<RecentActivity>,
}

impl RecentActivity {
    pub fn to_presence_activity(&self) -> PresenceActivity {
        PresenceActivity {
            activity_type: self.activity_type.clone(),
            name: Some(self.name.clone()),
            application_id: self.application_id.clone(),
            details: self.details.clone(),
            state: self.state.clone(),
            url: self.url.clone(),
            assets: self.assets.clone(),
            ..PresenceActivity::default()
        }
    }

    pub fn identity(&self) -> String {
        activity_identity(
            &self.activity_type,
            self.application_id.as_deref(),
            &self.name,
        )
    }
}

pub fn activity_identity(activity_type: &str, application_id: Option<&str>, name: &str) -> String {
    format!(
        "{activity_type}|{}|{name}",
        application_id.unwrap_or_default()
    )
}

pub fn visible_recent_activities(
    rows: &[RecentActivity],
    live: &[PresenceActivity],
) -> Vec<RecentActivity> {
    let live_keys: HashSet<String> = live
        .iter()
        .map(|activity| {
            activity_identity(
                &activity.activity_type,
                activity.application_id.as_deref(),
                activity.name.as_deref().unwrap_or_default(),
            )
        })
        .collect();
    let mut seen = HashSet::new();
    rows.iter()
        .filter(|row| !live_keys.contains(&row.identity()))
        .filter(|row| seen.insert(row.identity()))
        .cloned()
        .collect()
}

pub fn format_activity_duration(started_at: Option<i64>, ended_at: i64) -> Option<String> {
    let started_at = started_at?;
    (started_at <= ended_at).then(|| format_track_clock(ended_at - started_at))
}

pub fn relative_time_from_now(timestamp_ms: i64, now_ms: i64) -> String {
    let elapsed = (now_ms - timestamp_ms).abs();
    let seconds = (elapsed as f64 / SECOND as f64).round() as i64;
    let minutes = (elapsed as f64 / MINUTE as f64).round() as i64;
    let hours = (elapsed as f64 / HOUR as f64).round() as i64;
    let days = (elapsed as f64 / DAY as f64).round() as i64;
    let months = (elapsed as f64 / (30.4375 * DAY as f64)).round() as i64;
    let years = (elapsed as f64 / (365.25 * DAY as f64)).round() as i64;
    let (unit, number) = if seconds < 45 {
        (RelativeUnit::Seconds, seconds)
    } else if seconds < 90 {
        (RelativeUnit::Minute, 1)
    } else if minutes < 45 {
        (RelativeUnit::Minutes, minutes)
    } else if minutes < 90 {
        (RelativeUnit::Hour, 1)
    } else if hours < 22 {
        (RelativeUnit::Hours, hours)
    } else if hours < 36 {
        (RelativeUnit::Day, 1)
    } else if days < 26 {
        (RelativeUnit::Days, days)
    } else if days < 46 {
        (RelativeUnit::Month, 1)
    } else if days < 320 {
        (RelativeUnit::Months, months.max(2))
    } else if months < 18 {
        (RelativeUnit::Year, 1)
    } else {
        (RelativeUnit::Years, years.max(2))
    };
    mutualzz_i18n::relative_time(unit, number, timestamp_ms > now_ms)
}

pub fn recent_activity_time_line(row: &RecentActivity, now_ms: i64) -> String {
    let time = relative_time_from_now(row.ended_at, now_ms);
    match format_activity_duration(row.started_at, row.ended_at) {
        Some(duration) => {
            let key = if row.activity_type == "listening" {
                "settings:profile.blocks.listenedForEnded"
            } else {
                "settings:profile.blocks.playedForEnded"
            };
            mutualzz_i18n::t_args(key, &[("duration", &duration), ("time", &time)])
        }
        None => mutualzz_i18n::t_args("settings:profile.blocks.endedAgo", &[("time", &time)]),
    }
}

pub fn recent_activity_type_label(activity_type: &str) -> String {
    mutualzz_i18n::t(if activity_type == "listening" {
        "common:activity.listened"
    } else {
        "common:activity.played"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, ended_at: i64) -> RecentActivity {
        RecentActivity {
            activity_type: "playing".to_owned(),
            name: name.to_owned(),
            application_id: None,
            details: None,
            state: None,
            url: None,
            assets: None,
            started_at: Some(ended_at - 65 * SECOND),
            ended_at,
        }
    }

    #[test]
    fn relative_times_follow_dayjs_thresholds() {
        let now = 1_000_000_000_000;
        assert_eq!(
            relative_time_from_now(now - 10 * SECOND, now),
            "a few seconds ago"
        );
        assert_eq!(
            relative_time_from_now(now - 60 * SECOND, now),
            "a minute ago"
        );
        assert_eq!(
            relative_time_from_now(now - 5 * MINUTE, now),
            "5 minutes ago"
        );
        assert_eq!(relative_time_from_now(now - 3 * HOUR, now), "3 hours ago");
        assert_eq!(relative_time_from_now(now - 30 * HOUR, now), "a day ago");
        assert_eq!(relative_time_from_now(now - 4 * DAY, now), "4 days ago");
    }

    #[test]
    fn live_and_duplicate_rows_are_hidden() {
        let live = vec![row("Live", 0).to_presence_activity()];
        let rows = vec![
            row("Live", 5),
            row("Old", 4),
            row("Old", 3),
            row("Other", 2),
        ];
        let visible = visible_recent_activities(&rows, &live);
        let names: Vec<&str> = visible.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Old", "Other"]);
        assert_eq!(
            recent_activity_time_line(&row("Old", 1_000 * MINUTE), 1_000 * MINUTE + 5 * MINUTE),
            "Played for 1:05 · Ended 5 minutes ago"
        );
    }
}
