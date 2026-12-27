use chrono::{DateTime, Datelike, Local, Timelike, Utc};
use mutualzz_i18n::{AbsoluteTimestampStyle, CalendarTime, t, t_args};
use mutualzz_protocol::{Channel, ChannelType, User};
use serde::{Deserialize, Serialize};

use crate::ClientState;
use crate::date_format::calendar_time;
use crate::permissions::{PERMISSION_CONNECT, PERMISSION_VIEW_CHANNEL, has_permission};
use crate::query::QueryKey;

pub const SPACE_EVENTS_STALE_SECS: u64 = 60;
pub const SPACE_EVENT_INTERESTED_STALE_SECS: u64 = 30;
pub const SPACE_EVENT_NAME_MAX_LENGTH: usize = 100;
pub const SPACE_EVENT_DESCRIPTION_MAX_LENGTH: usize = 1000;
pub const SPACE_EVENT_LOCATION_MAX_LENGTH: usize = 100;

pub const PERMISSION_MANAGE_EVENTS: u64 = 1 << 48;
pub const PERMISSION_CREATE_EVENTS: u64 = 1 << 49;

pub const SPACE_EVENT_ENTITY_VOICE: u8 = 2;
pub const SPACE_EVENT_ENTITY_EXTERNAL: u8 = 3;

pub const SPACE_EVENT_STATUS_SCHEDULED: u8 = 1;
pub const SPACE_EVENT_STATUS_ACTIVE: u8 = 2;
pub const SPACE_EVENT_STATUS_COMPLETED: u8 = 3;
pub const SPACE_EVENT_STATUS_CANCELED: u8 = 4;

pub const SPACE_EVENT_FREQUENCY_YEARLY: u8 = 0;
pub const SPACE_EVENT_FREQUENCY_MONTHLY: u8 = 1;
pub const SPACE_EVENT_FREQUENCY_WEEKLY: u8 = 2;
pub const SPACE_EVENT_FREQUENCY_DAILY: u8 = 3;

const WORK_WEEK: [u8; 5] = [0, 1, 2, 3, 4];
const WEEKEND: [u8; 2] = [5, 6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpaceEventNWeekday {
    pub n: u8,
    pub day: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEventRecurrence {
    pub frequency: u8,
    pub interval: u8,
    pub by_weekday: Option<Vec<u8>>,
    pub by_n_weekday: Option<Vec<SpaceEventNWeekday>>,
    pub by_month: Option<Vec<u32>>,
    pub by_month_day: Option<Vec<u32>>,
    pub timezone: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEvent {
    pub id: String,
    pub space_id: String,
    #[serde(default)]
    pub creator_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub starts_at: String,
    #[serde(default)]
    pub ends_at: Option<String>,
    pub entity_type: u8,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    pub status: u8,
    #[serde(default)]
    pub recurrence: Option<SpaceEventRecurrence>,
    #[serde(default)]
    pub interested_count: i64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub interested: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEventInterestedUser {
    pub user_id: String,
    #[serde(default)]
    pub user: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEventDeletePayload {
    pub id: String,
    pub space_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEventUserPayload {
    pub event_id: String,
    pub space_id: String,
    pub user_id: String,
    pub interested_count: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEventBody {
    pub name: String,
    pub description: Option<String>,
    pub ends_at: Option<String>,
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recurrence: Option<Option<SpaceEventRecurrence>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<()>,
}

pub fn space_events_query_key(space_id: &str) -> QueryKey {
    QueryKey::new(["spaces", space_id, "events"])
}

pub fn space_event_interested_query_key(space_id: &str, event_id: &str) -> QueryKey {
    QueryKey::new(["spaces", space_id, "events", event_id, "interested"])
}

pub fn is_final_status(status: u8) -> bool {
    status == SPACE_EVENT_STATUS_COMPLETED || status == SPACE_EVENT_STATUS_CANCELED
}

pub fn is_live(event: &SpaceEvent) -> bool {
    event.status == SPACE_EVENT_STATUS_ACTIVE
}

pub fn can_start_by_hand(event: &SpaceEvent) -> bool {
    event.status == SPACE_EVENT_STATUS_SCHEDULED && event.entity_type == SPACE_EVENT_ENTITY_VOICE
}

fn start_millis(event: &SpaceEvent) -> i64 {
    parse_time(&event.starts_at).map_or(0, |time| time.timestamp_millis())
}

pub fn parse_time(iso: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

fn sort_by_start(events: &mut [SpaceEvent]) {
    events.sort_by(|left, right| {
        start_millis(left)
            .cmp(&start_millis(right))
            .then_with(|| left.id.cmp(&right.id))
    });
}

pub fn upsert_event(events: &mut Vec<SpaceEvent>, mut event: SpaceEvent, interested: Option<bool>) {
    let previous = events
        .iter()
        .position(|candidate| candidate.id == event.id)
        .map(|index| events.remove(index));
    if is_final_status(event.status) {
        return;
    }
    event.interested = interested
        .or(previous.map(|previous| previous.interested))
        .unwrap_or(false);
    events.push(event);
    sort_by_start(events);
}

pub fn remove_event(events: &mut Vec<SpaceEvent>, event_id: &str) {
    events.retain(|event| event.id != event_id);
}

pub fn apply_interest(
    events: &mut [SpaceEvent],
    payload: &SpaceEventUserPayload,
    added: bool,
    my_id: Option<&str>,
) {
    for event in events
        .iter_mut()
        .filter(|event| event.id == payload.event_id)
    {
        event.interested_count = payload.interested_count;
        if my_id == Some(payload.user_id.as_str()) {
            event.interested = added;
        }
    }
}

pub fn set_interest_optimistic(events: &mut [SpaceEvent], event_id: &str, interested: bool) {
    for event in events
        .iter_mut()
        .filter(|event| event.id == event_id && event.interested != interested)
    {
        event.interested = interested;
        event.interested_count = (event.interested_count + if interested { 1 } else { -1 }).max(0);
    }
}

fn space_channels<'state>(state: &'state ClientState, space_id: &str) -> Vec<&'state Channel> {
    state
        .channels
        .values()
        .filter(|channel| channel.space_id.as_deref() == Some(space_id))
        .collect()
}

pub fn event_channel<'state>(
    state: &'state ClientState,
    event: &SpaceEvent,
) -> Option<&'state Channel> {
    let channel_id = event.channel_id.as_deref()?;
    state
        .channels
        .get(channel_id)
        .filter(|channel| channel.space_id.as_deref() == Some(event.space_id.as_str()))
}

pub fn visible_events(state: &ClientState, events: &[SpaceEvent]) -> Vec<SpaceEvent> {
    events
        .iter()
        .filter(|event| event.channel_id.is_none() || event_channel(state, event).is_some())
        .cloned()
        .collect()
}

fn has_event_flag(
    state: &ClientState,
    space_id: &str,
    flag: u64,
    channel: Option<&Channel>,
) -> bool {
    match channel {
        Some(channel) => state.has_channel_permission(&channel.id, flag),
        None => has_permission(state.own_space_permissions(space_id), flag),
    }
}

fn can_connect(state: &ClientState, channel: &Channel) -> bool {
    match state.own_channel_permissions(&channel.id) {
        None => true,
        Some(bits) => {
            has_permission(bits, PERMISSION_VIEW_CHANNEL)
                && has_permission(bits, PERMISSION_CONNECT)
        }
    }
}

pub fn can_place_voice_event(state: &ClientState, space_id: &str, channel: &Channel) -> bool {
    can_connect(state, channel)
        && (has_event_flag(state, space_id, PERMISSION_CREATE_EVENTS, Some(channel))
            || has_event_flag(state, space_id, PERMISSION_MANAGE_EVENTS, Some(channel)))
}

pub fn can_place_external_event(state: &ClientState, space_id: &str) -> bool {
    has_event_flag(state, space_id, PERMISSION_CREATE_EVENTS, None)
        || has_event_flag(state, space_id, PERMISSION_MANAGE_EVENTS, None)
}

pub fn event_voice_channels<'state>(
    state: &'state ClientState,
    space_id: &str,
) -> Vec<&'state Channel> {
    let mut channels: Vec<&Channel> = space_channels(state, space_id)
        .into_iter()
        .filter(|channel| channel.channel_type == ChannelType::Voice)
        .filter(|channel| can_place_voice_event(state, space_id, channel))
        .collect();
    channels.sort_by_key(|channel| channel.position);
    channels
}

pub fn can_create_events(state: &ClientState, space_id: &str) -> bool {
    state.current_user.is_some()
        && (can_place_external_event(state, space_id)
            || !event_voice_channels(state, space_id).is_empty())
}

pub fn can_manage_event(state: &ClientState, event: &SpaceEvent) -> bool {
    let Some(user) = state.current_user.as_ref() else {
        return false;
    };
    let channel = event_channel(state, event);
    if event.channel_id.is_some() && channel.is_none() {
        return false;
    }
    if has_event_flag(state, &event.space_id, PERMISSION_MANAGE_EVENTS, channel) {
        return true;
    }
    has_event_flag(state, &event.space_id, PERMISSION_CREATE_EVENTS, channel)
        && event.creator_id.as_deref() == Some(user.id.as_str())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind {
    None,
    Weekly,
    Biweekly,
    Monthly,
    Yearly,
    Weekdays,
}

pub const REPEAT_KINDS: [RepeatKind; 6] = [
    RepeatKind::None,
    RepeatKind::Weekly,
    RepeatKind::Biweekly,
    RepeatKind::Monthly,
    RepeatKind::Yearly,
    RepeatKind::Weekdays,
];

impl RepeatKind {
    pub fn value(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Weekly => "weekly",
            Self::Biweekly => "biweekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
            Self::Weekdays => "weekdays",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        REPEAT_KINDS.into_iter().find(|kind| kind.value() == value)
    }
}

pub fn weekday_of(date: &DateTime<Local>) -> u8 {
    date.weekday().num_days_from_monday() as u8
}

pub fn nth_weekday_of(date: &DateTime<Local>) -> u8 {
    date.day().div_ceil(7) as u8
}

pub fn local_timezone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_error| "UTC".to_owned())
}

fn daily_set_for(weekday: u8) -> Vec<u8> {
    if WORK_WEEK.contains(&weekday) {
        WORK_WEEK.to_vec()
    } else {
        WEEKEND.to_vec()
    }
}

pub fn build_recurrence(
    kind: RepeatKind,
    starts_at: &DateTime<Local>,
) -> Option<SpaceEventRecurrence> {
    let weekday = weekday_of(starts_at);
    let base = SpaceEventRecurrence {
        frequency: SPACE_EVENT_FREQUENCY_WEEKLY,
        interval: 1,
        by_weekday: None,
        by_n_weekday: None,
        by_month: None,
        by_month_day: None,
        timezone: local_timezone(),
    };
    match kind {
        RepeatKind::None => None,
        RepeatKind::Weekly => Some(SpaceEventRecurrence {
            by_weekday: Some(vec![weekday]),
            ..base
        }),
        RepeatKind::Biweekly => Some(SpaceEventRecurrence {
            interval: 2,
            by_weekday: Some(vec![weekday]),
            ..base
        }),
        RepeatKind::Monthly => Some(SpaceEventRecurrence {
            frequency: SPACE_EVENT_FREQUENCY_MONTHLY,
            by_n_weekday: Some(vec![SpaceEventNWeekday {
                n: nth_weekday_of(starts_at),
                day: weekday,
            }]),
            ..base
        }),
        RepeatKind::Yearly => Some(SpaceEventRecurrence {
            frequency: SPACE_EVENT_FREQUENCY_YEARLY,
            by_month: Some(vec![starts_at.month()]),
            by_month_day: Some(vec![starts_at.day()]),
            ..base
        }),
        RepeatKind::Weekdays => Some(SpaceEventRecurrence {
            frequency: SPACE_EVENT_FREQUENCY_DAILY,
            by_weekday: Some(daily_set_for(weekday)),
            ..base
        }),
    }
}

pub fn repeat_kind_of(recurrence: Option<&SpaceEventRecurrence>) -> RepeatKind {
    let Some(recurrence) = recurrence else {
        return RepeatKind::None;
    };
    match recurrence.frequency {
        SPACE_EVENT_FREQUENCY_WEEKLY if recurrence.interval == 2 => RepeatKind::Biweekly,
        SPACE_EVENT_FREQUENCY_WEEKLY => RepeatKind::Weekly,
        SPACE_EVENT_FREQUENCY_MONTHLY => RepeatKind::Monthly,
        SPACE_EVENT_FREQUENCY_YEARLY => RepeatKind::Yearly,
        SPACE_EVENT_FREQUENCY_DAILY => RepeatKind::Weekdays,
        _ => RepeatKind::None,
    }
}

fn weekday_name(weekday: u8) -> &'static str {
    mutualzz_i18n::weekday_name(
        mutualzz_i18n::current_locale(),
        (usize::from(weekday) + 1) % 7,
    )
}

fn month_day_name(month: u32, day: u32) -> String {
    mutualzz_i18n::absolute_timestamp_text(
        mutualzz_i18n::current_locale(),
        AbsoluteTimestampStyle::MonthDay,
        &CalendarTime {
            year: 2024,
            month,
            day,
            weekday: 0,
            hour: 0,
            minute: 0,
        },
        0,
    )
}

fn is_weekend_set(weekdays: Option<&Vec<u8>>) -> bool {
    weekdays.is_some_and(|days| days.iter().all(|day| WEEKEND.contains(day)))
}

pub fn repeat_label(recurrence: Option<&SpaceEventRecurrence>) -> String {
    let Some(recurrence) = recurrence else {
        return t("space:events.repeat.none");
    };
    let weekday = recurrence
        .by_weekday
        .as_ref()
        .and_then(|days| days.first().copied())
        .unwrap_or(0);
    match repeat_kind_of(Some(recurrence)) {
        RepeatKind::Weekly => t_args(
            "space:events.repeat.weekly",
            &[("weekday", &weekday_name(weekday))],
        ),
        RepeatKind::Biweekly => t_args(
            "space:events.repeat.biweekly",
            &[("weekday", &weekday_name(weekday))],
        ),
        RepeatKind::Monthly => {
            let target = recurrence
                .by_n_weekday
                .as_ref()
                .and_then(|targets| targets.first().copied());
            let nth = t(&format!(
                "space:events.repeat.nth{}",
                target.map_or(1, |target| target.n)
            ));
            t_args(
                "space:events.repeat.monthly",
                &[
                    ("nth", &nth),
                    (
                        "weekday",
                        &weekday_name(target.map_or(weekday, |target| target.day)),
                    ),
                ],
            )
        }
        RepeatKind::Yearly => {
            let month = recurrence
                .by_month
                .as_ref()
                .and_then(|months| months.first().copied())
                .unwrap_or(1);
            let day = recurrence
                .by_month_day
                .as_ref()
                .and_then(|days| days.first().copied())
                .unwrap_or(1);
            t_args(
                "space:events.repeat.yearly",
                &[("date", &month_day_name(month, day))],
            )
        }
        RepeatKind::Weekdays => {
            if is_weekend_set(recurrence.by_weekday.as_ref()) {
                t("space:events.repeat.weekends")
            } else {
                t("space:events.repeat.weekdays")
            }
        }
        RepeatKind::None => t("space:events.repeat.none"),
    }
}

pub fn format_event_time(iso: &str) -> String {
    let Some(time) = parse_time(iso) else {
        return String::new();
    };
    let local = time.with_timezone(&Local);
    mutualzz_i18n::absolute_timestamp_text(
        mutualzz_i18n::current_locale(),
        AbsoluteTimestampStyle::EventTime,
        &calendar_time(&local),
        local.second(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn event(id: &str, starts_at: &str, status: u8) -> SpaceEvent {
        SpaceEvent {
            id: id.into(),
            space_id: "1".into(),
            creator_id: None,
            name: id.into(),
            description: None,
            starts_at: starts_at.into(),
            ends_at: None,
            entity_type: SPACE_EVENT_ENTITY_EXTERNAL,
            channel_id: None,
            location: Some("Park".into()),
            image: None,
            status,
            recurrence: None,
            interested_count: 0,
            created_at: String::new(),
            interested: false,
        }
    }

    #[test]
    fn upsert_sorts_by_start_keeps_interest_and_drops_final_events() {
        let mut events = vec![event("2", "2027-01-02T10:00:00.000Z", 1)];
        events[0].interested = true;
        upsert_event(&mut events, event("1", "2027-01-01T10:00:00.000Z", 1), None);
        upsert_event(&mut events, event("2", "2027-01-02T10:00:00.000Z", 2), None);
        assert_eq!(
            events
                .iter()
                .map(|event| event.id.as_str())
                .collect::<Vec<_>>(),
            ["1", "2"]
        );
        assert!(events[1].interested);
        upsert_event(&mut events, event("1", "2027-01-01T10:00:00.000Z", 3), None);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn optimistic_interest_never_goes_below_zero() {
        let mut events = vec![event("1", "2027-01-01T10:00:00.000Z", 1)];
        set_interest_optimistic(&mut events, "1", false);
        assert_eq!(events[0].interested_count, 0);
        set_interest_optimistic(&mut events, "1", true);
        assert_eq!(events[0].interested_count, 1);
        assert!(events[0].interested);
    }

    #[test]
    fn recurrence_presets_round_trip() {
        let saturday = Local.with_ymd_and_hms(2027, 1, 16, 18, 0, 0).unwrap();
        for kind in REPEAT_KINDS {
            let recurrence = build_recurrence(kind, &saturday);
            assert_eq!(repeat_kind_of(recurrence.as_ref()), kind);
        }
        let weekdays = build_recurrence(RepeatKind::Weekdays, &saturday).unwrap();
        assert_eq!(weekdays.by_weekday, Some(vec![5, 6]));
        let monthly = build_recurrence(RepeatKind::Monthly, &saturday).unwrap();
        assert_eq!(
            monthly.by_n_weekday,
            Some(vec![SpaceEventNWeekday { n: 3, day: 5 }])
        );
    }
}
