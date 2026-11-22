use chrono::{Datelike, Duration as ChronoDuration, Local, TimeZone};
use serde::{Deserialize, Serialize};

use crate::presence::{ActivityEmoji, PresenceActivity};

pub const LOCAL_CLEAR_GUARD_MS: i64 = 5000;
pub const MAX_CUSTOM_STATUS_LENGTH: usize = 128;
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

pub const STATUS_DURATION_OPTIONS: [Option<i64>; 6] = [
    Some(15 * MINUTE_MS),
    Some(HOUR_MS),
    Some(4 * HOUR_MS),
    Some(DAY_MS),
    Some(3 * DAY_MS),
    None,
];

pub fn status_duration_label(duration_ms: Option<i64>) -> String {
    let Some(duration_ms) = duration_ms else {
        return "Forever".to_owned();
    };
    let (count, unit) = if duration_ms >= DAY_MS {
        (duration_ms / DAY_MS, "day")
    } else if duration_ms >= HOUR_MS {
        (duration_ms / HOUR_MS, "hour")
    } else {
        (duration_ms / MINUTE_MS, "minute")
    };
    if count == 1 {
        format!("{count} {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

pub fn custom_status_clear_label(duration_ms: Option<i64>, now_ms: i64) -> String {
    let Some(duration_ms) = duration_ms else {
        return "Don't clear".to_owned();
    };
    let (Some(now), Some(clear_at)) = (
        Local.timestamp_millis_opt(now_ms).single(),
        Local.timestamp_millis_opt(now_ms + duration_ms).single(),
    ) else {
        return "Don't clear".to_owned();
    };
    let time = clear_at.format("%-I:%M %p").to_string();
    let same_day = |first: chrono::DateTime<Local>, second: chrono::DateTime<Local>| {
        first.year() == second.year() && first.ordinal() == second.ordinal()
    };
    if same_day(clear_at, now) {
        return format!("Clear today at {time}");
    }
    if same_day(clear_at, now + ChronoDuration::days(1)) {
        return format!("Clear tomorrow at {time}");
    }
    format!("Clear {} at {time}", clear_at.format("%b %-d"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusEmoji {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animated: Option<bool>,
}

impl StatusEmoji {
    pub fn from_activity_emoji(emoji: ActivityEmoji) -> Self {
        Self {
            id: emoji.id,
            name: emoji.name,
            animated: emoji.animated,
        }
    }
}

pub fn has_status_emoji(emoji: Option<&StatusEmoji>) -> bool {
    emoji.is_some_and(|emoji| !emoji.name.trim().is_empty() || emoji.id.is_some())
}

pub fn has_custom_status_content(text: &str, emoji: Option<&StatusEmoji>) -> bool {
    !text.trim().is_empty() || has_status_emoji(emoji)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomStatusSnapshot {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub emoji: Option<StatusEmoji>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomStatusSchedule {
    pub text: String,
    #[serde(default)]
    pub emoji: Option<StatusEmoji>,
    #[serde(default)]
    pub revert_to: Option<CustomStatusSnapshot>,
    pub until: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceSchedule {
    pub status: String,
    pub revert_to: String,
    pub until: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomStatusState {
    pub text: String,
    pub emoji: Option<StatusEmoji>,
    pub enabled: bool,
    pub sync_lyrics: bool,
    pub scheduled_custom_status: Option<CustomStatusSchedule>,
    #[serde(skip)]
    local_clear_at: Option<i64>,
}

impl CustomStatusState {
    fn active_schedule(&self, now_ms: i64) -> Option<&CustomStatusSchedule> {
        self.scheduled_custom_status
            .as_ref()
            .filter(|schedule| schedule.until > now_ms)
    }

    pub fn effective_text(&self, now_ms: i64) -> String {
        if let Some(schedule) = self.active_schedule(now_ms) {
            return schedule.text.clone();
        }
        if self.enabled {
            self.text.clone()
        } else {
            String::new()
        }
    }

    pub fn effective_emoji(&self, now_ms: i64) -> Option<StatusEmoji> {
        if let Some(schedule) = self.active_schedule(now_ms) {
            return schedule.emoji.clone();
        }
        if self.enabled {
            self.emoji.clone()
        } else {
            None
        }
    }

    pub fn activity(&self, now_ms: i64) -> Option<PresenceActivity> {
        let text = self.effective_text(now_ms);
        let emoji = self.effective_emoji(now_ms);
        if !has_custom_status_content(&text, emoji.as_ref()) {
            return None;
        }
        let mut extra = serde_json::Map::new();
        if let Some(emoji) = emoji
            && let Ok(value) = serde_json::to_value(emoji)
        {
            extra.insert("emoji".to_owned(), value);
        }
        Some(PresenceActivity {
            activity_type: "custom".to_owned(),
            name: Some(String::new()),
            state: Some(text),
            extra,
            ..PresenceActivity::default()
        })
    }

    pub fn set(&mut self, text: &str, emoji: Option<Option<StatusEmoji>>) {
        self.local_clear_at = None;
        self.text = text.trim().to_owned();
        if let Some(emoji) = emoji {
            self.emoji = emoji;
        }
        self.enabled = has_custom_status_content(&self.text, self.emoji.as_ref());
    }

    pub fn set_snapshot(&mut self, snapshot: &CustomStatusSnapshot) {
        self.local_clear_at = None;
        self.text = snapshot
            .text
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        self.emoji = snapshot.emoji.clone();
        self.enabled = has_custom_status_content(&self.text, self.emoji.as_ref());
    }

    pub fn clear(&mut self, now_ms: i64) {
        self.text.clear();
        self.emoji = None;
        self.enabled = false;
        self.scheduled_custom_status = None;
        self.local_clear_at = Some(now_ms);
    }

    fn recently_cleared(&self, now_ms: i64) -> bool {
        self.local_clear_at
            .is_some_and(|cleared_at| now_ms - cleared_at < LOCAL_CLEAR_GUARD_MS)
    }

    pub fn set_scheduled(&mut self, schedule: Option<CustomStatusSchedule>, now_ms: i64) {
        match schedule {
            Some(schedule) if schedule.until > now_ms => {
                if self.recently_cleared(now_ms) {
                    return;
                }
                self.text = schedule.text.clone();
                self.emoji = schedule.emoji.clone();
                self.enabled = has_custom_status_content(&schedule.text, schedule.emoji.as_ref());
                self.scheduled_custom_status = Some(schedule);
            }
            _ => self.scheduled_custom_status = None,
        }
    }

    pub fn sync_from_presence_activity(
        &mut self,
        activity: Option<&PresenceActivity>,
        now_ms: i64,
    ) {
        if self.active_schedule(now_ms).is_some() {
            return;
        }
        let incoming = activity.filter(|activity| activity.activity_type == "custom");
        let incoming_text = incoming
            .map(|activity| {
                let state = activity.state.as_deref().map(str::trim).unwrap_or_default();
                if state.is_empty() {
                    activity
                        .name
                        .as_deref()
                        .map(str::trim)
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    state.to_owned()
                }
            })
            .unwrap_or_default();
        let incoming_emoji = incoming
            .and_then(PresenceActivity::emoji)
            .map(StatusEmoji::from_activity_emoji);
        let has_incoming = incoming.is_some()
            && has_custom_status_content(&incoming_text, incoming_emoji.as_ref());
        if self.recently_cleared(now_ms) {
            if has_incoming {
                return;
            }
            self.local_clear_at = None;
        }
        if !has_incoming {
            self.text.clear();
            self.emoji = None;
            self.enabled = false;
            return;
        }
        self.set_snapshot(&CustomStatusSnapshot {
            text: Some(incoming_text).filter(|text| !text.is_empty()),
            emoji: incoming_emoji,
        });
    }

    pub fn take_expired_schedule(&mut self, now_ms: i64) -> Option<CustomStatusSchedule> {
        let expired = self
            .scheduled_custom_status
            .as_ref()
            .is_some_and(|schedule| schedule.until <= now_ms);
        if expired {
            self.scheduled_custom_status.take()
        } else {
            None
        }
    }
}

pub fn effective_status(
    scheduled: Option<&PresenceSchedule>,
    current_status: &str,
    now_ms: i64,
) -> String {
    if let Some(schedule) = scheduled.filter(|schedule| schedule.until > now_ms) {
        return schedule.status.clone();
    }
    if current_status == "offline" {
        "online".to_owned()
    } else {
        current_status.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_labels_match_electron() {
        let labels: Vec<String> = STATUS_DURATION_OPTIONS
            .iter()
            .map(|duration| status_duration_label(*duration))
            .collect();
        assert_eq!(
            labels,
            [
                "15 minutes",
                "1 hour",
                "4 hours",
                "1 day",
                "3 days",
                "Forever"
            ]
        );
        assert_eq!(custom_status_clear_label(None, 0), "Don't clear");
    }

    #[test]
    fn schedules_win_until_they_expire() {
        let mut state = CustomStatusState::default();
        state.set("away", Some(None));
        assert_eq!(state.effective_text(0), "away");
        state.set_scheduled(
            Some(CustomStatusSchedule {
                text: "lunch".to_owned(),
                emoji: None,
                revert_to: None,
                until: 100,
            }),
            0,
        );
        assert_eq!(state.effective_text(50), "lunch");
        let activity = state.activity(50).unwrap();
        assert_eq!(activity.state.as_deref(), Some("lunch"));
        assert!(state.take_expired_schedule(50).is_none());
        assert!(state.take_expired_schedule(100).is_some());
    }

    #[test]
    fn a_local_clear_ignores_stale_incoming_status_for_five_seconds() {
        let mut state = CustomStatusState::default();
        state.set("hi", Some(None));
        state.clear(1_000);
        let stale = PresenceActivity {
            activity_type: "custom".to_owned(),
            state: Some("hi".to_owned()),
            ..PresenceActivity::default()
        };
        state.sync_from_presence_activity(Some(&stale), 2_000);
        assert!(!state.enabled);
        state.sync_from_presence_activity(Some(&stale), 7_000);
        assert!(state.enabled);
        assert_eq!(state.effective_text(7_000), "hi");
    }

    #[test]
    fn effective_status_uses_schedule_and_never_offline() {
        let schedule = PresenceSchedule {
            status: "dnd".to_owned(),
            revert_to: "online".to_owned(),
            until: 10,
        };
        assert_eq!(effective_status(Some(&schedule), "idle", 5), "dnd");
        assert_eq!(effective_status(Some(&schedule), "idle", 10), "idle");
        assert_eq!(effective_status(None, "offline", 0), "online");
    }
}
