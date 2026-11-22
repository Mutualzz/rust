use chrono::{DateTime, Local, TimeZone, Utc};

use crate::recent_activity::relative_time_from_now;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountdownState {
    Invalid,
    Remaining { days: i64, hours: i64, minutes: i64 },
    Today,
    Happened(String),
}

pub fn parse_countdown_target(target_at: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(target_at.trim())
        .ok()
        .map(|parsed| parsed.with_timezone(&Utc))
}

pub fn countdown_state(target_at: &str, now_ms: i64) -> CountdownState {
    let Some(target) = parse_countdown_target(target_at) else {
        return CountdownState::Invalid;
    };
    let target_ms = target.timestamp_millis();
    let remaining = target_ms - now_ms;
    if remaining > 0 {
        return CountdownState::Remaining {
            days: remaining / DAY_MS,
            hours: (remaining % DAY_MS) / HOUR_MS,
            minutes: (remaining % HOUR_MS) / MINUTE_MS,
        };
    }
    let same_day = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .is_some_and(|now| now.date_naive() == target.with_timezone(&Local).date_naive());
    if same_day {
        CountdownState::Today
    } else {
        CountdownState::Happened(relative_time_from_now(target_ms, now_ms))
    }
}

pub fn format_countdown_target(target_at: &str) -> Option<String> {
    let target = parse_countdown_target(target_at)?.with_timezone(&Local);
    Some(target.format("%b %-d, %Y, %-I:%M %p").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_time_splits_into_days_hours_minutes() {
        let now = parse_countdown_target("2026-01-01T00:00:00Z")
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            countdown_state("2026-01-03T05:07:30Z", now),
            CountdownState::Remaining {
                days: 2,
                hours: 5,
                minutes: 7
            }
        );
        assert_eq!(countdown_state("not a date", now), CountdownState::Invalid);
    }

    #[test]
    fn past_targets_report_how_long_ago() {
        let now = parse_countdown_target("2026-03-01T12:00:00Z")
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            countdown_state("2026-02-01T12:00:00Z", now),
            CountdownState::Happened("a month ago".to_owned())
        );
    }
}
