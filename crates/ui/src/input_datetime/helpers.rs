use chrono::{NaiveDate, NaiveDateTime};

use crate::calendar::{
    CalendarLocale, DateTimeType, HourCycle, PatternPart, display_pattern, format_pattern,
    parse_date_time_value,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisplayField {
    Year,
    Month,
    Day,
    Hour,
    Minute,
}

fn field_order(pattern: &[PatternPart]) -> Vec<DisplayField> {
    pattern
        .iter()
        .filter_map(|part| match part {
            PatternPart::Year => Some(DisplayField::Year),
            PatternPart::Month | PatternPart::MonthTwoDigit => Some(DisplayField::Month),
            PatternPart::Day | PatternPart::DayTwoDigit => Some(DisplayField::Day),
            PatternPart::Hour => Some(DisplayField::Hour),
            PatternPart::Minute => Some(DisplayField::Minute),
            _ => None,
        })
        .collect()
}

fn pm_label(pattern: &[PatternPart], locale: &CalendarLocale) -> &'static str {
    pattern
        .iter()
        .find_map(|part| match part {
            PatternPart::DayPeriod(labels) => Some(labels[1]),
            _ => None,
        })
        .unwrap_or(locale.day_periods[1])
}

fn digit_runs(text: &str) -> Vec<&str> {
    text.split(|character: char| !character.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .collect()
}

pub fn format_display_value(
    value: Option<NaiveDateTime>,
    locale: &CalendarLocale,
    date_type: DateTimeType,
    hour_cycle: HourCycle,
) -> String {
    value
        .map(|value| {
            format_pattern(
                display_pattern(locale, date_type, hour_cycle),
                value,
                locale,
                false,
            )
        })
        .unwrap_or_default()
}

pub fn parse_display_value(
    text: &str,
    locale: &CalendarLocale,
    date_type: DateTimeType,
    hour_cycle: HourCycle,
    reference: NaiveDate,
) -> Option<NaiveDateTime> {
    let pattern = display_pattern(locale, date_type, hour_cycle);
    let order = field_order(pattern);
    let numbers = digit_runs(text);
    if numbers.len() != order.len() {
        return None;
    }

    let field = |wanted: DisplayField| {
        order
            .iter()
            .position(|field| *field == wanted)
            .map(|index| numbers[index])
    };

    if date_type != DateTimeType::Time && field(DisplayField::Year)?.len() != 4 {
        return None;
    }

    let mut hours: u32 = field(DisplayField::Hour)
        .map(|hours| hours.parse().ok())
        .unwrap_or(Some(0))?;
    if hour_cycle == HourCycle::H12 && hours <= 12 {
        let pm = pm_label(pattern, locale).to_lowercase();
        let is_pm = !pm.is_empty() && text.to_lowercase().contains(&pm);
        hours = hours % 12 + if is_pm { 12 } else { 0 };
    }

    let pad = |value: Option<&str>| format!("{:0>2}", value.unwrap_or_default());
    let date_part = format!(
        "{}-{}-{}",
        field(DisplayField::Year).unwrap_or_default(),
        pad(field(DisplayField::Month)),
        pad(field(DisplayField::Day))
    );
    let time_part = format!("{:02}:{}", hours, pad(field(DisplayField::Minute)));
    let value = match date_type {
        DateTimeType::Date => date_part,
        DateTimeType::Time => time_part,
        DateTimeType::DateTimeLocal => format!("{date_part}T{time_part}"),
    };
    parse_date_time_value(&value, date_type, reference)
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::calendar::{calendar_locale, format_date_time_value, locale_hour_cycle};

    fn parse(text: &str, date_type: DateTimeType, tag: &str) -> String {
        let locale = calendar_locale(Some(tag));
        let reference = NaiveDate::from_ymd_opt(2026, 11, 27).expect("valid date");
        format_date_time_value(
            parse_display_value(
                text,
                locale,
                date_type,
                locale_hour_cycle(locale),
                reference,
            ),
            date_type,
        )
    }

    #[test]
    fn reads_typed_text_in_the_locale_order() {
        let cases = [
            ("3/15/2026", DateTimeType::Date, "en", "2026-03-15"),
            ("03-15-2026", DateTimeType::Date, "en", "2026-03-15"),
            ("15.3.2026", DateTimeType::Date, "de", "2026-03-15"),
            ("2026/3/15", DateTimeType::Date, "ja", "2026-03-15"),
            (
                "12/25/2026 3:30 pm",
                DateTimeType::DateTimeLocal,
                "en",
                "2026-12-25T15:30",
            ),
            (
                "12/25/2026 15:30",
                DateTimeType::DateTimeLocal,
                "en",
                "2026-12-25T15:30",
            ),
            (
                "12/25/2026 12:00 am",
                DateTimeType::DateTimeLocal,
                "en",
                "2026-12-25T00:00",
            ),
            (
                "12/25/2026 12:00 pm",
                DateTimeType::DateTimeLocal,
                "en",
                "2026-12-25T12:00",
            ),
            (
                "25.12.2026 15:30",
                DateTimeType::DateTimeLocal,
                "de",
                "2026-12-25T15:30",
            ),
            (
                "2026. 12. 25. PM 3:30",
                DateTimeType::DateTimeLocal,
                "ko",
                "2026-12-25T15:30",
            ),
            ("9:05 pm", DateTimeType::Time, "en", "21:05"),
            ("21:05", DateTimeType::Time, "de", "21:05"),
        ];
        for (text, date_type, tag, expected) in cases {
            assert_eq!(parse(text, date_type, tag), expected, "{text} ({tag})");
        }
    }

    #[test]
    fn rejects_incomplete_or_impossible_text() {
        let cases = [
            ("2/31/2026", DateTimeType::Date),
            ("3/15/26", DateTimeType::Date),
            ("3/15", DateTimeType::Date),
            ("hello", DateTimeType::Date),
            ("12/25/2026", DateTimeType::DateTimeLocal),
        ];
        for (text, date_type) in cases {
            assert_eq!(parse(text, date_type, "en"), "", "{text}");
        }
    }

    #[test]
    fn round_trips_its_own_display_text() {
        let value = NaiveDate::from_ymd_opt(2026, 11, 27)
            .and_then(|date| date.and_hms_opt(15, 30, 0))
            .expect("valid date");
        for tag in ["en", "de", "ja", "ko", "ar", "zh-CN", "pt-BR", "ru"] {
            let locale = calendar_locale(Some(tag));
            let cycle = locale_hour_cycle(locale);
            let text =
                format_display_value(Some(value), locale, DateTimeType::DateTimeLocal, cycle);
            assert_eq!(
                parse_display_value(
                    &text,
                    locale,
                    DateTimeType::DateTimeLocal,
                    cycle,
                    value.date()
                ),
                Some(value),
                "{tag}: {text}"
            );
        }
    }
}
