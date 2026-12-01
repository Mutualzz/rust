use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

use super::locale_data::CALENDAR_LOCALES;
use super::locale_data_types::{CalendarLocale, PatternPart};
use super::types::{CalendarView, DateTimeType, HourCycle};

const DAYS_PER_WEEK: usize = 7;
const WEEKS_IN_GRID: usize = 6;
const MONTHS_PER_YEAR: i32 = 12;
pub const YEARS_PER_PAGE: i32 = 12;

pub fn calendar_locale(tag: Option<&str>) -> &'static CalendarLocale {
    let fallback = &CALENDAR_LOCALES[0];
    let Some(tag) = tag else {
        return fallback;
    };
    let normalized = tag.replace('_', "-");
    CALENDAR_LOCALES
        .iter()
        .find(|locale| locale.tag.eq_ignore_ascii_case(&normalized))
        .or_else(|| {
            let language = normalized.split('-').next().unwrap_or_default();
            CALENDAR_LOCALES.iter().find(|locale| {
                locale
                    .tag
                    .split('-')
                    .next()
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(language))
            })
        })
        .unwrap_or(fallback)
}

pub fn locale_hour_cycle(locale: &CalendarLocale) -> HourCycle {
    if locale.twelve_hour {
        HourCycle::H12
    } else {
        HourCycle::H23
    }
}

pub struct WeekdayLabel {
    pub narrow: &'static str,
    pub long: &'static str,
}

pub fn weekday_labels(locale: &CalendarLocale, week_starts_on: u8) -> Vec<WeekdayLabel> {
    (0..DAYS_PER_WEEK)
        .map(|index| {
            let weekday = (week_starts_on as usize + index) % DAYS_PER_WEEK;
            WeekdayLabel {
                narrow: locale.weekday_narrow[weekday],
                long: locale.weekday_long[weekday],
            }
        })
        .collect()
}

pub fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let next = first.and_then(|first| first.checked_add_months(chrono::Months::new(1)));
    match (first, next) {
        (Some(first), Some(next)) => (next - first).num_days() as u32,
        _ => 30,
    }
}

pub fn month_grid(year: i32, month: u32, week_starts_on: u8) -> Vec<Vec<NaiveDate>> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    let first_weekday = first.weekday().num_days_from_sunday() as i64;
    let leading_days = (first_weekday - week_starts_on as i64).rem_euclid(DAYS_PER_WEEK as i64);
    let grid_start = first - Duration::days(leading_days);
    (0..WEEKS_IN_GRID)
        .map(|week| {
            (0..DAYS_PER_WEEK)
                .map(|day| grid_start + Duration::days((week * DAYS_PER_WEEK + day) as i64))
                .collect()
        })
        .collect()
}

pub fn add_days(date: NaiveDateTime, amount: i64) -> NaiveDateTime {
    date + Duration::days(amount)
}

pub fn add_months(date: NaiveDateTime, amount: i32) -> NaiveDateTime {
    let month_index = date.year() * MONTHS_PER_YEAR + date.month0() as i32 + amount;
    let year = month_index.div_euclid(MONTHS_PER_YEAR);
    let month = month_index.rem_euclid(MONTHS_PER_YEAR) as u32 + 1;
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
        .map(|target| target.and_time(date.time()))
        .unwrap_or(date)
}

pub fn is_same_day(first: NaiveDateTime, second: NaiveDateTime) -> bool {
    first.date() == second.date()
}

pub fn is_same_month(first: NaiveDateTime, second: NaiveDateTime) -> bool {
    first.year() == second.year() && first.month() == second.month()
}

pub fn is_same_year(first: NaiveDateTime, second: NaiveDateTime) -> bool {
    first.year() == second.year()
}

pub fn is_day_disabled(
    day: NaiveDate,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
) -> bool {
    min.is_some_and(|min| day < min.date()) || max.is_some_and(|max| day > max.date())
}

pub fn clamp_date_time(
    value: NaiveDateTime,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
) -> NaiveDateTime {
    match (min, max) {
        (Some(min), _) if value < min => min,
        (_, Some(max)) if value > max => max,
        _ => value,
    }
}

pub fn year_page_start(year: i32) -> i32 {
    year.div_euclid(YEARS_PER_PAGE) * YEARS_PER_PAGE
}

pub fn view_step_in_months(view: CalendarView) -> i32 {
    match view {
        CalendarView::Day => 1,
        CalendarView::Month => MONTHS_PER_YEAR,
        CalendarView::Year => MONTHS_PER_YEAR * YEARS_PER_PAGE,
    }
}

pub fn view_range(view: CalendarView, anchor: NaiveDate) -> (NaiveDate, NaiveDate) {
    let year = anchor.year();
    let (first_year, last_year) = match view {
        CalendarView::Day => {
            let start = first_of_month(anchor);
            let end = start
                .with_day(days_in_month(year, anchor.month()))
                .unwrap_or(start);
            return (start, end);
        }
        CalendarView::Month => (year, year),
        CalendarView::Year => {
            let first = year_page_start(year);
            (first, first + YEARS_PER_PAGE - 1)
        }
    };
    (
        NaiveDate::from_ymd_opt(first_year, 1, 1).unwrap_or(anchor),
        NaiveDate::from_ymd_opt(last_year, 12, 31).unwrap_or(anchor),
    )
}

pub fn is_in_view_range(date: NaiveDate, view: CalendarView, anchor: NaiveDate) -> bool {
    let (start, end) = view_range(view, anchor);
    date >= start && date <= end
}

pub fn is_range_disabled(
    start: NaiveDate,
    end: NaiveDate,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
) -> bool {
    is_day_disabled(end, min, None) || is_day_disabled(start, None, max)
}

fn parse_date_part(value: &str) -> Option<NaiveDate> {
    let mut pieces = value.split('-');
    let year = pieces.next().filter(|piece| piece.len() == 4)?;
    let month = pieces.next().filter(|piece| piece.len() == 2)?;
    let day = pieces.next().filter(|piece| piece.len() == 2)?;
    if pieces.next().is_some() {
        return None;
    }
    let all_digits = [year, month, day]
        .iter()
        .all(|piece| piece.bytes().all(|byte| byte.is_ascii_digit()));
    if !all_digits {
        return None;
    }
    NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)
}

fn parse_time_part(value: &str) -> Option<NaiveTime> {
    let mut pieces = value.split(':');
    let hours = pieces.next().filter(|piece| piece.len() == 2)?;
    let minutes = pieces.next().filter(|piece| piece.len() == 2)?;
    if let Some(seconds) = pieces.next() {
        let whole_seconds = seconds.split('.').next().unwrap_or_default();
        if whole_seconds.len() != 2 || !whole_seconds.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
    }
    if pieces.next().is_some() {
        return None;
    }
    if !(hours.bytes().all(|byte| byte.is_ascii_digit())
        && minutes.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    NaiveTime::from_hms_opt(hours.parse().ok()?, minutes.parse().ok()?, 0)
}

pub fn parse_date_time_value(
    value: &str,
    date_type: DateTimeType,
    reference: NaiveDate,
) -> Option<NaiveDateTime> {
    if value.is_empty() {
        return None;
    }
    match date_type {
        DateTimeType::Time => parse_time_part(value).map(|time| reference.and_time(time)),
        DateTimeType::Date => {
            let date_part = value.split('T').next().unwrap_or_default();
            parse_date_part(date_part).map(|date| date.and_time(NaiveTime::MIN))
        }
        DateTimeType::DateTimeLocal => {
            let (date_part, time_part) = value.split_once('T')?;
            Some(parse_date_part(date_part)?.and_time(parse_time_part(time_part)?))
        }
    }
}

pub fn format_date_time_value(value: Option<NaiveDateTime>, date_type: DateTimeType) -> String {
    let Some(value) = value else {
        return String::new();
    };
    let date_part = format!(
        "{:04}-{:02}-{:02}",
        value.year(),
        value.month(),
        value.day()
    );
    let time_part = format!("{:02}:{:02}", value.hour(), value.minute());
    match date_type {
        DateTimeType::Date => date_part,
        DateTimeType::Time => time_part,
        DateTimeType::DateTimeLocal => format!("{date_part}T{time_part}"),
    }
}

fn localize_digits(number: &str, locale: &CalendarLocale) -> String {
    number
        .chars()
        .map(|character| match character.to_digit(10) {
            Some(digit) => locale.digits[digit as usize].to_owned(),
            None => character.to_string(),
        })
        .collect()
}

pub fn format_pattern(
    parts: &[PatternPart],
    value: NaiveDateTime,
    locale: &CalendarLocale,
    locale_digits: bool,
) -> String {
    let number = |text: String| {
        if locale_digits {
            localize_digits(&text, locale)
        } else {
            text
        }
    };
    let twelve_hour = parts
        .iter()
        .any(|part| matches!(part, PatternPart::DayPeriod(_)));
    parts
        .iter()
        .map(|part| match part {
            PatternPart::Literal(text) => (*text).to_owned(),
            PatternPart::Year => number(value.year().to_string()),
            PatternPart::Month => number(value.month().to_string()),
            PatternPart::MonthTwoDigit => number(format!("{:02}", value.month())),
            PatternPart::MonthName(names) => names[value.month0() as usize].to_owned(),
            PatternPart::Day => number(value.day().to_string()),
            PatternPart::DayTwoDigit => number(format!("{:02}", value.day())),
            PatternPart::Weekday(names) => {
                names[value.weekday().num_days_from_sunday() as usize].to_owned()
            }
            PatternPart::Hour => {
                let hours = if twelve_hour {
                    match value.hour() % 12 {
                        0 => 12,
                        hours => hours,
                    }
                } else {
                    value.hour()
                };
                number(format!("{hours:02}"))
            }
            PatternPart::Minute => number(format!("{:02}", value.minute())),
            PatternPart::DayPeriod(labels) => labels[usize::from(value.hour() >= 12)].to_owned(),
        })
        .collect()
}

pub fn format_month_year(value: NaiveDateTime, locale: &CalendarLocale) -> String {
    format_pattern(locale.month_year, value, locale, true)
}

pub fn format_year(value: NaiveDateTime, locale: &CalendarLocale) -> String {
    format_pattern(locale.year, value, locale, true)
}

pub fn format_full_date(value: NaiveDateTime, locale: &CalendarLocale) -> String {
    format_pattern(locale.full_date, value, locale, true)
}

pub fn display_pattern(
    locale: &CalendarLocale,
    date_type: DateTimeType,
    hour_cycle: HourCycle,
) -> &'static [PatternPart] {
    match (date_type, hour_cycle) {
        (DateTimeType::Date, _) => locale.numeric_date,
        (DateTimeType::Time, HourCycle::H12) => locale.numeric_time_12,
        (DateTimeType::Time, HourCycle::H23) => locale.numeric_time_23,
        (DateTimeType::DateTimeLocal, HourCycle::H12) => locale.numeric_date_time_12,
        (DateTimeType::DateTimeLocal, HourCycle::H23) => locale.numeric_date_time_23,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date_time(year: i32, month: u32, day: u32, hours: u32, minutes: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(year, month, day)
            .and_then(|date| date.and_hms_opt(hours, minutes, 0))
            .expect("valid date")
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid date")
    }

    #[test]
    fn resolves_locales_like_the_app_tags() {
        assert_eq!(calendar_locale(Some("pt-BR")).tag, "pt-BR");
        assert_eq!(calendar_locale(Some("de-AT")).tag, "de");
        assert_eq!(calendar_locale(Some("zh_TW")).tag, "zh-TW");
        assert_eq!(calendar_locale(Some("xx")).tag, "en");
        assert_eq!(calendar_locale(None).tag, "en");
    }

    #[test]
    fn locale_defaults_match_intl() {
        assert_eq!(calendar_locale(Some("en")).week_start, 0);
        assert_eq!(calendar_locale(Some("de")).week_start, 1);
        assert_eq!(calendar_locale(Some("ar")).week_start, 6);
        assert_eq!(
            locale_hour_cycle(calendar_locale(Some("en"))),
            HourCycle::H12
        );
        assert_eq!(
            locale_hour_cycle(calendar_locale(Some("de"))),
            HourCycle::H23
        );
    }

    #[test]
    fn rotates_weekday_labels_to_the_week_start() {
        let locale = calendar_locale(Some("en"));
        assert_eq!(weekday_labels(locale, 0)[0].long, "Sunday");
        assert_eq!(weekday_labels(locale, 1)[0].long, "Monday");
        assert_eq!(weekday_labels(locale, 1)[6].long, "Sunday");
    }

    #[test]
    fn month_grid_is_six_weeks_starting_on_the_week_start() {
        let sunday_first = month_grid(2026, 11, 0);
        assert_eq!(sunday_first.len(), 6);
        assert!(sunday_first.iter().all(|week| week.len() == 7));
        assert_eq!(sunday_first[0][0], date(2026, 11, 1));
        let monday_first = month_grid(2026, 11, 1);
        assert_eq!(monday_first[0][0], date(2026, 10, 26));
        assert_eq!(monday_first[5][6], date(2026, 12, 6));
    }

    #[test]
    fn add_months_clamps_to_the_shorter_month() {
        assert_eq!(
            add_months(date_time(2026, 1, 31, 9, 15), 1),
            date_time(2026, 2, 28, 9, 15)
        );
        assert_eq!(
            add_months(date_time(2028, 1, 31, 0, 0), 1),
            date_time(2028, 2, 29, 0, 0)
        );
        assert_eq!(
            add_months(date_time(2026, 1, 15, 0, 0), -1),
            date_time(2025, 12, 15, 0, 0)
        );
    }

    #[test]
    fn min_day_stays_enabled_when_min_has_a_later_time() {
        let min = Some(date_time(2026, 11, 27, 14, 30));
        assert!(!is_day_disabled(date(2026, 11, 27), min, None));
        assert!(is_day_disabled(date(2026, 11, 26), min, None));
    }

    #[test]
    fn clamps_into_range() {
        let min = date_time(2026, 11, 27, 14, 30);
        let max = date_time(2026, 12, 1, 0, 0);
        assert_eq!(
            clamp_date_time(date_time(2026, 11, 27, 9, 0), Some(min), Some(max)),
            min
        );
        assert_eq!(
            clamp_date_time(date_time(2027, 1, 1, 0, 0), Some(min), Some(max)),
            max
        );
    }

    #[test]
    fn view_ranges_cover_a_month_a_year_and_twelve_years() {
        let anchor = date(2026, 11, 15);
        assert_eq!(
            view_range(CalendarView::Day, anchor),
            (date(2026, 11, 1), date(2026, 11, 30))
        );
        assert_eq!(
            view_range(CalendarView::Month, anchor),
            (date(2026, 1, 1), date(2026, 12, 31))
        );
        assert_eq!(
            view_range(CalendarView::Year, anchor),
            (date(2016, 1, 1), date(2027, 12, 31))
        );
        assert_eq!(year_page_start(1995), 1992);
    }

    #[test]
    fn range_is_disabled_only_when_entirely_outside() {
        let min = Some(date_time(2026, 11, 10, 0, 0));
        let max = Some(date_time(2027, 2, 1, 0, 0));
        assert!(is_range_disabled(
            date(2026, 10, 1),
            date(2026, 10, 31),
            min,
            max
        ));
        assert!(!is_range_disabled(
            date(2026, 11, 1),
            date(2026, 11, 30),
            min,
            max
        ));
        assert!(is_range_disabled(
            date(2027, 3, 1),
            date(2027, 3, 31),
            min,
            max
        ));
    }

    #[test]
    fn parses_and_formats_value_strings() {
        let reference = date(2026, 5, 3);
        let cases = [
            ("2026-11-27", DateTimeType::Date, "2026-11-27"),
            (
                "2026-11-27T14:30",
                DateTimeType::DateTimeLocal,
                "2026-11-27T14:30",
            ),
            (
                "2026-11-27T14:30:45.123",
                DateTimeType::DateTimeLocal,
                "2026-11-27T14:30",
            ),
            ("08:05", DateTimeType::Time, "08:05"),
        ];
        for (input, date_type, expected) in cases {
            let parsed = parse_date_time_value(input, date_type, reference);
            assert_eq!(
                format_date_time_value(parsed, date_type),
                expected,
                "{input}"
            );
        }
        assert_eq!(
            parse_date_time_value("08:05", DateTimeType::Time, reference),
            Some(date_time(2026, 5, 3, 8, 5))
        );
    }

    #[test]
    fn rejects_invalid_value_strings() {
        let reference = date(2026, 5, 3);
        let cases = [
            ("", DateTimeType::Date),
            ("2026-02-31", DateTimeType::Date),
            ("2026-13-01", DateTimeType::Date),
            ("26-11-27", DateTimeType::Date),
            ("2026/11/27", DateTimeType::Date),
            ("2026-11-27", DateTimeType::DateTimeLocal),
            ("2026-11-27T24:00", DateTimeType::DateTimeLocal),
            ("2026-11-27T12:60", DateTimeType::DateTimeLocal),
            ("9:30", DateTimeType::Time),
        ];
        for (input, date_type) in cases {
            assert_eq!(
                parse_date_time_value(input, date_type, reference),
                None,
                "{input}"
            );
        }
    }

    #[test]
    fn formats_titles_and_labels_like_intl() {
        let value = date_time(2026, 11, 15, 15, 30);
        let english = calendar_locale(Some("en"));
        assert_eq!(format_month_year(value, english), "November 2026");
        assert_eq!(format_year(value, english), "2026");
        assert_eq!(
            format_full_date(value, english),
            "Sunday, November 15, 2026"
        );
        let german = calendar_locale(Some("de"));
        assert_eq!(
            format_full_date(value, german),
            "Sonntag, 15. November 2026"
        );
        assert_eq!(calendar_locale(Some("de")).month_short[2], "Mär");
    }

    #[test]
    fn display_patterns_follow_the_locale() {
        let value = date_time(2026, 11, 27, 15, 30);
        let english = calendar_locale(Some("en"));
        let format = |locale, date_type, cycle| {
            format_pattern(
                display_pattern(locale, date_type, cycle),
                value,
                locale,
                false,
            )
        };
        assert_eq!(
            format(english, DateTimeType::Date, HourCycle::H12),
            "11/27/2026"
        );
        assert_eq!(
            format(english, DateTimeType::DateTimeLocal, HourCycle::H12),
            "11/27/2026, 03:30\u{202f}PM"
        );
        assert_eq!(
            format(english, DateTimeType::DateTimeLocal, HourCycle::H23),
            "11/27/2026, 15:30"
        );
        let german = calendar_locale(Some("de"));
        assert_eq!(
            format(german, DateTimeType::Date, HourCycle::H23),
            "27.11.2026"
        );
        let japanese = calendar_locale(Some("ja"));
        assert_eq!(
            format(japanese, DateTimeType::Date, HourCycle::H23),
            "2026/11/27"
        );
    }
}
