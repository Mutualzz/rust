use chrono::{DateTime, Datelike, TimeZone, Timelike};
use mutualzz_i18n::CalendarTime;

pub fn calendar_time<Tz: TimeZone>(time: &DateTime<Tz>) -> CalendarTime {
    CalendarTime {
        year: time.year(),
        month: time.month(),
        day: time.day(),
        weekday: time.weekday().num_days_from_sunday(),
        hour: time.hour(),
        minute: time.minute(),
    }
}

pub fn format_date<Tz: TimeZone>(format: &str, time: &DateTime<Tz>) -> String {
    mutualzz_i18n::format_date(format, &calendar_time(time))
}

pub fn format_naive_date(format: &str, date: chrono::NaiveDate) -> String {
    mutualzz_i18n::format_date(
        format,
        &CalendarTime {
            year: date.year(),
            month: date.month(),
            day: date.day(),
            weekday: date.weekday().num_days_from_sunday(),
            hour: 0,
            minute: 0,
        },
    )
}
