use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike, Utc};
use mutualzz_i18n::{
    AbsoluteTimestampStyle, CalendarTime, absolute_timestamp_text, relative_timestamp_text,
};

use crate::date_format::calendar_time;
use crate::markdown::{ParsedTimestamp, TimestampStyle};

const MAX_CHRONO_SECONDS: i64 = 8_000_000_000_000;
const SECONDS_PER_DAY: i64 = 86_400;
const DAYS_PER_GREGORIAN_CYCLE: i64 = 146_097;
const YEARS_PER_GREGORIAN_CYCLE: i64 = 400;
const SOON_SECONDS: i64 = 2 * 60;
const SOON_INTERVAL_MILLIS: u64 = 1000;
const LATER_INTERVAL_MILLIS: u64 = 30_000;

pub fn absolute_timestamp(seconds: i64, style: TimestampStyle) -> Option<String> {
    let style = match style {
        TimestampStyle::ShortTime => AbsoluteTimestampStyle::ShortTime,
        TimestampStyle::MediumTime => AbsoluteTimestampStyle::MediumTime,
        TimestampStyle::ShortDate => AbsoluteTimestampStyle::ShortDate,
        TimestampStyle::LongDate => AbsoluteTimestampStyle::LongDate,
        TimestampStyle::LongDateTime => AbsoluteTimestampStyle::LongDateTime,
        TimestampStyle::FullDateTime => AbsoluteTimestampStyle::FullDateTime,
        TimestampStyle::Relative => return relative_timestamp(seconds),
    };
    let nearby_time =
        DateTime::from_timestamp(seconds, 0).filter(|_time| seconds.abs() < MAX_CHRONO_SECONDS);
    let (time, second) = match nearby_time {
        Some(time) => {
            let time = time.with_timezone(&Local);
            (calendar_time(&time), time.second())
        }
        None => distant_time(seconds),
    };
    Some(absolute_timestamp_text(
        mutualzz_i18n::current_locale(),
        style,
        &time,
        second,
    ))
}

pub fn numeric_date_text(iso_time: &str) -> Option<String> {
    let time = DateTime::parse_from_rfc3339(iso_time)
        .ok()?
        .with_timezone(&Local);
    Some(absolute_timestamp_text(
        mutualzz_i18n::current_locale(),
        AbsoluteTimestampStyle::NumericDate,
        &calendar_time(&time),
        time.second(),
    ))
}

fn distant_time(seconds: i64) -> (CalendarTime, u32) {
    let offset = i64::from(Local::now().offset().local_minus_utc());
    let local_seconds = seconds + offset;
    let days = local_seconds.div_euclid(SECONDS_PER_DAY);
    let second_of_day = local_seconds.rem_euclid(SECONDS_PER_DAY) as u32;
    let cycles = days.div_euclid(DAYS_PER_GREGORIAN_CYCLE);
    let day_of_cycle = days.rem_euclid(DAYS_PER_GREGORIAN_CYCLE);
    let date = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default()
        + chrono::Duration::days(day_of_cycle);
    (
        CalendarTime {
            year: (i64::from(date.year()) + cycles * YEARS_PER_GREGORIAN_CYCLE) as i32,
            month: date.month(),
            day: date.day(),
            weekday: date.weekday().num_days_from_sunday(),
            hour: second_of_day / 3600,
            minute: second_of_day / 60 % 60,
        },
        second_of_day % 60,
    )
}

pub fn relative_timestamp(seconds: i64) -> Option<String> {
    Some(relative_timestamp_text(
        mutualzz_i18n::current_locale(),
        seconds,
        Utc::now().timestamp_millis(),
    ))
}

pub fn relative_timestamp_interval(seconds: i64) -> u64 {
    if (seconds - Utc::now().timestamp()).abs() < SOON_SECONDS {
        SOON_INTERVAL_MILLIS
    } else {
        LATER_INTERVAL_MILLIS
    }
}

pub fn timestamp_label(timestamp: ParsedTimestamp) -> String {
    absolute_timestamp(timestamp.seconds, timestamp.style).unwrap_or_else(|| timestamp.raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distant_dates_match_the_calendar() {
        for seconds in [0, 1_700_000_000, -62_200_000_000, 4_000_000_000] {
            let offset = i64::from(Local::now().offset().local_minus_utc());
            let expected =
                DateTime::from_timestamp(seconds + offset, 0).map(|time| calendar_time(&time));
            assert_eq!(Some(distant_time(seconds).0), expected);
        }
        let (latest, _second) = distant_time(8_640_000_000_000);
        assert_eq!(latest.year, 275_760);
        assert!(absolute_timestamp(8_640_000_000_000, TimestampStyle::LongDate).is_some());
    }
}
