use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone};

const MORNING_HOUR: u32 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderPreset {
    TwentyMinutes,
    OneHour,
    ThreeHours,
    Tomorrow,
    OneWeek,
}

pub const REMINDER_PRESETS: [ReminderPreset; 5] = [
    ReminderPreset::TwentyMinutes,
    ReminderPreset::OneHour,
    ReminderPreset::ThreeHours,
    ReminderPreset::Tomorrow,
    ReminderPreset::OneWeek,
];

impl ReminderPreset {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::TwentyMinutes => "chat:reminders.presets.20m",
            Self::OneHour => "chat:reminders.presets.1h",
            Self::ThreeHours => "chat:reminders.presets.3h",
            Self::Tomorrow => "chat:reminders.presets.tomorrow",
            Self::OneWeek => "chat:reminders.presets.1w",
        }
    }
}

pub fn resolve_reminder_preset(preset: ReminderPreset, now: DateTime<Local>) -> DateTime<Local> {
    match preset {
        ReminderPreset::TwentyMinutes => now + Duration::minutes(20),
        ReminderPreset::OneHour => now + Duration::hours(1),
        ReminderPreset::ThreeHours => now + Duration::hours(3),
        ReminderPreset::Tomorrow => {
            let date = now.date_naive() + Duration::days(1);
            let morning =
                date.and_time(NaiveTime::from_hms_opt(MORNING_HOUR, 0, 0).unwrap_or_default());
            Local
                .from_local_datetime(&morning)
                .earliest()
                .unwrap_or(now + Duration::days(1))
        }
        ReminderPreset::OneWeek => now + Duration::days(7),
    }
}

pub fn format_preset_time(date: DateTime<Local>, now: DateTime<Local>) -> String {
    if date.date_naive() == now.date_naive() {
        date.format("%-I:%M %p").to_string()
    } else {
        date.format("%a %-I:%M %p").to_string()
    }
}

const AFTERNOON_HOUR: u32 = 13;
const MIN_CUSTOM_REMINDER_AHEAD_SECONDS: i64 = 60;
const MAX_REMINDER_AHEAD_DAYS: i64 = 365;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageSchedulePreset {
    TomorrowMorning,
    TomorrowAfternoon,
    NextMonday,
}

pub const MESSAGE_SCHEDULE_PRESETS: [MessageSchedulePreset; 3] = [
    MessageSchedulePreset::TomorrowMorning,
    MessageSchedulePreset::TomorrowAfternoon,
    MessageSchedulePreset::NextMonday,
];

fn local_at(date: chrono::NaiveDate, hour: u32, fallback: DateTime<Local>) -> DateTime<Local> {
    let time = date.and_time(NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or_default());
    Local
        .from_local_datetime(&time)
        .earliest()
        .unwrap_or(fallback)
}

pub fn resolve_message_schedule_preset(
    preset: MessageSchedulePreset,
    now: DateTime<Local>,
) -> DateTime<Local> {
    use chrono::Datelike;
    let tomorrow = now.date_naive() + Duration::days(1);
    match preset {
        MessageSchedulePreset::TomorrowMorning => local_at(tomorrow, MORNING_HOUR, now),
        MessageSchedulePreset::TomorrowAfternoon => local_at(tomorrow, AFTERNOON_HOUR, now),
        MessageSchedulePreset::NextMonday => {
            let weekday = now.weekday().num_days_from_sunday() as i64;
            let days_until_monday = match (1 - weekday).rem_euclid(7) {
                0 => 7,
                days => days,
            };
            local_at(
                now.date_naive() + Duration::days(days_until_monday),
                MORNING_HOUR,
                now,
            )
        }
    }
}

pub fn schedule_preset_label(preset: MessageSchedulePreset, time: DateTime<Local>) -> String {
    let formatted_time = crate::date_format::format_date("h:mma", &time);
    match preset {
        MessageSchedulePreset::NextMonday => mutualzz_i18n::t_args(
            "chat:scheduledMessages.dayAt",
            &[
                ("day", &crate::date_format::format_date("dddd", &time)),
                ("time", &formatted_time),
            ],
        ),
        _ => mutualzz_i18n::t_args(
            "chat:scheduledMessages.tomorrowAt",
            &[("time", &formatted_time)],
        ),
    }
}

pub fn is_valid_custom_reminder(remind_at: DateTime<Local>, now: DateTime<Local>) -> bool {
    let delay = remind_at - now;
    delay >= Duration::seconds(MIN_CUSTOM_REMINDER_AHEAD_SECONDS)
        && delay <= Duration::days(MAX_REMINDER_AHEAD_DAYS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_presets_follow_the_shared_utils() {
        let thursday = Local.with_ymd_and_hms(2026, 11, 19, 22, 30, 0).unwrap();
        let monday = Local.with_ymd_and_hms(2026, 11, 23, 8, 0, 0).unwrap();
        let morning =
            resolve_message_schedule_preset(MessageSchedulePreset::TomorrowMorning, thursday);
        assert_eq!(
            morning,
            Local.with_ymd_and_hms(2026, 11, 20, 9, 0, 0).unwrap()
        );
        assert_eq!(
            resolve_message_schedule_preset(MessageSchedulePreset::TomorrowAfternoon, thursday),
            Local.with_ymd_and_hms(2026, 11, 20, 13, 0, 0).unwrap()
        );
        let next_monday =
            resolve_message_schedule_preset(MessageSchedulePreset::NextMonday, thursday);
        assert_eq!(
            next_monday,
            Local.with_ymd_and_hms(2026, 11, 23, 9, 0, 0).unwrap()
        );
        assert_eq!(
            resolve_message_schedule_preset(MessageSchedulePreset::NextMonday, monday),
            Local.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap()
        );
        assert_eq!(
            schedule_preset_label(MessageSchedulePreset::TomorrowMorning, morning),
            "Tomorrow at 9:00am"
        );
        assert_eq!(
            schedule_preset_label(MessageSchedulePreset::NextMonday, next_monday),
            "Monday at 9:00am"
        );
        assert!(!is_valid_custom_reminder(
            thursday + Duration::seconds(30),
            thursday
        ));
        assert!(is_valid_custom_reminder(
            thursday + Duration::hours(1),
            thursday
        ));
        assert!(!is_valid_custom_reminder(
            thursday + Duration::days(366),
            thursday
        ));
    }

    #[test]
    fn presets_follow_the_shared_utils() {
        let now = Local.with_ymd_and_hms(2026, 11, 19, 22, 30, 0).unwrap();
        assert_eq!(
            resolve_reminder_preset(ReminderPreset::TwentyMinutes, now),
            Local.with_ymd_and_hms(2026, 11, 19, 22, 50, 0).unwrap()
        );
        assert_eq!(
            resolve_reminder_preset(ReminderPreset::Tomorrow, now),
            Local.with_ymd_and_hms(2026, 11, 20, 9, 0, 0).unwrap()
        );
        assert_eq!(
            resolve_reminder_preset(ReminderPreset::OneWeek, now),
            Local.with_ymd_and_hms(2026, 11, 26, 22, 30, 0).unwrap()
        );
        let later_today =
            resolve_reminder_preset(ReminderPreset::OneHour, now - Duration::hours(3));
        assert_eq!(format_preset_time(later_today, now), "8:30 PM");
        let tomorrow = resolve_reminder_preset(ReminderPreset::Tomorrow, now);
        assert_eq!(format_preset_time(tomorrow, now), "Fri 9:00 AM");
    }
}
