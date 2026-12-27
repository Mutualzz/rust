use crate::calendar::CalendarTime;
use crate::plural::{PluralCategory, plural_category};
use crate::timestamp_locale_data::TIMESTAMP_LOCALES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampPart {
    Literal(&'static str),
    Year,
    YearTwoDigit,
    Month,
    MonthTwoDigit,
    MonthName,
    MonthShort,
    Day,
    DayTwoDigit,
    Weekday,
    WeekdayShort,
    Hour,
    HourTwoDigit,
    HourTwelve,
    Minute,
    Second,
    DayPeriod,
    EventDayPeriod,
}

pub type RelativeTemplates = &'static [(PluralCategory, &'static str)];

pub struct TimestampLocale {
    pub tag: &'static str,
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
    pub short_months: [&'static str; 12],
    pub short_weekdays: [&'static str; 7],
    pub day_periods: [&'static str; 24],
    pub event_day_periods: [&'static str; 24],
    pub short_time: &'static [TimestampPart],
    pub medium_time: &'static [TimestampPart],
    pub short_date: &'static [TimestampPart],
    pub numeric_date: &'static [TimestampPart],
    pub long_date: &'static [TimestampPart],
    pub long_date_time: &'static [TimestampPart],
    pub full_date_time: &'static [TimestampPart],
    pub event_time: &'static [TimestampPart],
    pub month_day: &'static [TimestampPart],
    pub group_separator: &'static str,
    pub groups_four_digits: bool,
    pub relative_past: [RelativeTemplates; 6],
    pub relative_future: [RelativeTemplates; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsoluteTimestampStyle {
    ShortTime,
    MediumTime,
    ShortDate,
    NumericDate,
    LongDate,
    LongDateTime,
    FullDateTime,
    EventTime,
    MonthDay,
}

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const MONTH: i64 = 30 * DAY;
const YEAR: i64 = 365 * DAY;
const RELATIVE_UNIT_SECONDS: [i64; 6] = [1, MINUTE, HOUR, DAY, MONTH, YEAR];

fn timestamp_locale(locale: &str) -> &'static TimestampLocale {
    TIMESTAMP_LOCALES
        .iter()
        .find(|data| data.tag == locale)
        .unwrap_or(&TIMESTAMP_LOCALES[0])
}

fn render_part(
    part: TimestampPart,
    data: &TimestampLocale,
    time: &CalendarTime,
    second: u32,
) -> String {
    let twelve_hour = match time.hour % 12 {
        0 => 12,
        hour => hour,
    };
    let year_of_era = if time.year > 0 {
        time.year
    } else {
        1 - time.year
    };
    match part {
        TimestampPart::Literal(literal) => literal.to_owned(),
        TimestampPart::Year => year_of_era.to_string(),
        TimestampPart::YearTwoDigit => format!("{:02}", year_of_era % 100),
        TimestampPart::Month => time.month.to_string(),
        TimestampPart::MonthTwoDigit => format!("{:02}", time.month),
        TimestampPart::MonthName => data
            .months
            .get((time.month as usize).saturating_sub(1))
            .copied()
            .unwrap_or_default()
            .to_owned(),
        TimestampPart::MonthShort => data
            .short_months
            .get((time.month as usize).saturating_sub(1))
            .copied()
            .unwrap_or_default()
            .to_owned(),
        TimestampPart::Day => time.day.to_string(),
        TimestampPart::DayTwoDigit => format!("{:02}", time.day),
        TimestampPart::Weekday => data
            .weekdays
            .get(time.weekday as usize)
            .copied()
            .unwrap_or_default()
            .to_owned(),
        TimestampPart::WeekdayShort => data
            .short_weekdays
            .get(time.weekday as usize)
            .copied()
            .unwrap_or_default()
            .to_owned(),
        TimestampPart::Hour => time.hour.to_string(),
        TimestampPart::HourTwoDigit => format!("{:02}", time.hour),
        TimestampPart::HourTwelve => twelve_hour.to_string(),
        TimestampPart::Minute => format!("{:02}", time.minute),
        TimestampPart::Second => format!("{second:02}"),
        TimestampPart::EventDayPeriod => data
            .event_day_periods
            .get(time.hour as usize)
            .copied()
            .unwrap_or_default()
            .to_owned(),
        TimestampPart::DayPeriod => data
            .day_periods
            .get(time.hour as usize)
            .copied()
            .unwrap_or_default()
            .to_owned(),
    }
}

pub fn absolute_timestamp_text(
    locale: &str,
    style: AbsoluteTimestampStyle,
    time: &CalendarTime,
    second: u32,
) -> String {
    let data = timestamp_locale(locale);
    let parts = match style {
        AbsoluteTimestampStyle::ShortTime => data.short_time,
        AbsoluteTimestampStyle::MediumTime => data.medium_time,
        AbsoluteTimestampStyle::ShortDate => data.short_date,
        AbsoluteTimestampStyle::NumericDate => data.numeric_date,
        AbsoluteTimestampStyle::LongDate => data.long_date,
        AbsoluteTimestampStyle::LongDateTime => data.long_date_time,
        AbsoluteTimestampStyle::FullDateTime => data.full_date_time,
        AbsoluteTimestampStyle::EventTime => data.event_time,
        AbsoluteTimestampStyle::MonthDay => data.month_day,
    };
    parts
        .iter()
        .map(|part| render_part(*part, data, time, second))
        .collect()
}

fn grouped_number(number: i64, data: &TimestampLocale) -> String {
    let digits = number.to_string();
    if digits.len() <= 3 || (digits.len() == 4 && !data.groups_four_digits) {
        return digits;
    }
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push_str(data.group_separator);
        }
        grouped.push(digit);
    }
    grouped
}

fn rounded_division(distance: i64, unit_seconds: i64) -> i64 {
    (distance + unit_seconds / 2) / unit_seconds
}

pub fn relative_timestamp_text(locale: &str, seconds: i64, now_millis: i64) -> String {
    let data = timestamp_locale(locale);
    let difference_millis = seconds * 1000 - now_millis;
    let distance = (difference_millis + 500).div_euclid(1000).abs();
    let unit_index = RELATIVE_UNIT_SECONDS
        .iter()
        .enumerate()
        .position(|(index, unit_seconds)| {
            RELATIVE_UNIT_SECONDS
                .get(index + 1)
                .is_none_or(|next_unit_seconds| {
                    rounded_division(distance, *unit_seconds) * unit_seconds < *next_unit_seconds
                })
        })
        .unwrap_or(RELATIVE_UNIT_SECONDS.len() - 1);
    let count = rounded_division(distance, RELATIVE_UNIT_SECONDS[unit_index]);
    let templates = if difference_millis < 0 {
        data.relative_past[unit_index]
    } else {
        data.relative_future[unit_index]
    };
    let category = plural_category(data.tag, count);
    let template = templates
        .iter()
        .find(|(template_category, _template)| *template_category == category)
        .or_else(|| {
            templates
                .iter()
                .find(|(template_category, _template)| *template_category == PluralCategory::Other)
        })
        .map(|(_category, template)| *template)
        .unwrap_or_default();
    template.replace("{0}", &grouped_number(count, data))
}

pub fn weekday_name(locale: &str, weekday_from_sunday: usize) -> &'static str {
    timestamp_locale(locale)
        .weekdays
        .get(weekday_from_sunday % 7)
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: CalendarTime = CalendarTime {
        year: 2026,
        month: 3,
        day: 5,
        weekday: 4,
        hour: 0,
        minute: 7,
    };

    #[test]
    fn absolute_text_matches_intl() {
        let text = |locale, style| absolute_timestamp_text(locale, style, &SAMPLE, 9);
        assert_eq!(
            text("en", AbsoluteTimestampStyle::FullDateTime),
            "Thursday, March 5, 2026 at 12:07 AM"
        );
        assert_eq!(text("en", AbsoluteTimestampStyle::ShortDate), "3/5/26");
        assert_eq!(text("en", AbsoluteTimestampStyle::NumericDate), "3/5/2026");
        assert_eq!(text("de", AbsoluteTimestampStyle::NumericDate), "5.3.2026");
        assert_eq!(
            text("ru", AbsoluteTimestampStyle::NumericDate),
            "05.03.2026"
        );
        assert_eq!(text("de", AbsoluteTimestampStyle::MediumTime), "00:07:09");
        assert_eq!(
            text("ru", AbsoluteTimestampStyle::LongDateTime),
            "5 марта 2026 г. в 00:07"
        );
        assert_eq!(
            text("ko", AbsoluteTimestampStyle::LongDate),
            "2026년 3월 5일"
        );
    }

    #[test]
    fn relative_text_matches_intl() {
        let text = |locale, seconds| relative_timestamp_text(locale, seconds, 0);
        assert_eq!(text("en", 1), "in 1 second");
        assert_eq!(text("en", 59), "in 59 seconds");
        assert_eq!(text("en", 90), "in 2 minutes");
        assert_eq!(text("en", 59 * MINUTE + 40), "in 1 hour");
        assert_eq!(text("en", -3 * DAY), "3 days ago");
        assert_eq!(text("ru", 2 * DAY), "через 2 дня");
        assert_eq!(text("ar", 2 * DAY), "خلال يومين");
        assert_eq!(text("en", -12_345 * YEAR), "12,345 years ago");
        assert_eq!(text("pl", -1_234 * YEAR), "1234 lata temu");
        assert_eq!(relative_timestamp_text("en", 0, 400), "0 seconds ago");
    }
}
