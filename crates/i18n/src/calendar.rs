use crate::locale_data_types::locale_data;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarBucket {
    LastWeek,
    LastDay,
    SameDay,
    NextDay,
    NextWeek,
    SameElse,
}

impl CalendarBucket {
    pub fn from_day_offset(day_offset: i64) -> Self {
        match day_offset {
            -6..=-2 => Self::LastWeek,
            -1 => Self::LastDay,
            0 => Self::SameDay,
            1 => Self::NextDay,
            2..=6 => Self::NextWeek,
            _ => Self::SameElse,
        }
    }

    pub fn translation_key(self) -> Option<&'static str> {
        match self {
            Self::LastWeek => Some("common:calendar.lastWeek"),
            Self::LastDay => Some("common:calendar.lastDay"),
            Self::SameDay => Some("common:calendar.sameDay"),
            Self::NextDay => Some("common:calendar.nextDay"),
            Self::NextWeek => None,
            Self::SameElse => Some("common:calendar.sameElse"),
        }
    }
}

pub const NEXT_WEEK_FORMAT: &str = "dddd [at] h:mm A";

fn meridiem(locale: &str, hour: u32, minute: u32, lowercase: bool) -> String {
    let localized = match locale {
        "ar" => Some(if hour > 12 { "م" } else { "ص" }),
        "ja" => Some(if hour < 12 { "午前" } else { "午後" }),
        "ko" => Some(if hour < 12 { "오전" } else { "오후" }),
        "ru" => Some(match hour {
            0..4 => "ночи",
            4..12 => "утра",
            12..17 => "дня",
            _ => "вечера",
        }),
        "zh-CN" | "zh-TW" => Some(match hour * 100 + minute {
            0..600 => "凌晨",
            600..900 => "早上",
            900..1100 => "上午",
            1100..1300 => "中午",
            1300..1800 => "下午",
            _ => "晚上",
        }),
        _ => None,
    };
    match localized {
        Some(text) => text.to_owned(),
        None if lowercase => (if hour < 12 { "am" } else { "pm" }).to_owned(),
        None => (if hour < 12 { "AM" } else { "PM" }).to_owned(),
    }
}

fn token_length(format: &[char], start: usize) -> usize {
    let first = format[start];
    let run = format[start..]
        .iter()
        .take_while(|character| **character == first)
        .count();
    let max = match first {
        'Y' => {
            return if run >= 4 {
                4
            } else if run >= 2 {
                2
            } else {
                0
            };
        }
        'M' | 'd' => 4,
        'D' | 'H' | 'h' | 'm' | 's' | 'Z' => 2,
        'a' | 'A' => 1,
        'S' => return if run >= 3 { 3 } else { 0 },
        _ => 0,
    };
    run.min(max)
}

fn format_token(token: &str, locale: &str, format: &[char], time: &CalendarTime) -> String {
    let data = locale_data(locale);
    let month_index = (time.month.max(1) as usize - 1) % 12;
    let use_format_case = data.month_format_rule.uses_format_case(format);
    let twelve_hour = if time.hour.is_multiple_of(12) {
        12
    } else {
        time.hour % 12
    };
    match token {
        "YYYY" => format!("{:04}", time.year),
        "YY" => {
            let year = time.year.to_string();
            year[year.len().saturating_sub(2)..].to_owned()
        }
        "M" => time.month.to_string(),
        "MM" => format!("{:02}", time.month),
        "MMM" => match data.months_short_format {
            Some(format_case) if use_format_case => format_case[month_index].to_owned(),
            _ => data.months_short[month_index].to_owned(),
        },
        "MMMM" => match data.months_format {
            Some(format_case) if use_format_case => format_case[month_index].to_owned(),
            _ => data.months[month_index].to_owned(),
        },
        "D" => time.day.to_string(),
        "DD" => format!("{:02}", time.day),
        "d" => time.weekday.to_string(),
        "ddd" => data.weekdays_short[time.weekday as usize % 7].to_owned(),
        "dddd" => data.weekdays[time.weekday as usize % 7].to_owned(),
        "H" => time.hour.to_string(),
        "HH" => format!("{:02}", time.hour),
        "h" => twelve_hour.to_string(),
        "hh" => format!("{twelve_hour:02}"),
        "a" => meridiem(locale, time.hour, time.minute, true),
        "A" => meridiem(locale, time.hour, time.minute, false),
        "m" => time.minute.to_string(),
        "mm" => format!("{:02}", time.minute),
        _ => token.to_owned(),
    }
}

pub fn format_dayjs(locale: &str, format: &str, time: &CalendarTime) -> String {
    let characters: Vec<char> = format.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    while index < characters.len() {
        if characters[index] == '['
            && let Some(close) = characters[index + 1..]
                .iter()
                .position(|character| *character == ']')
            && close > 0
        {
            output.extend(&characters[index + 1..index + 1 + close]);
            index += close + 2;
            continue;
        }
        let length = token_length(&characters, index);
        if length == 0 {
            output.push(characters[index]);
            index += 1;
            continue;
        }
        let token: String = characters[index..index + length].iter().collect();
        output.push_str(&format_token(&token, locale, &characters, time));
        index += length;
    }
    output
}

pub fn calendar_format(
    locale: &str,
    day_offset: i64,
    time: &CalendarTime,
    format_for: impl Fn(&'static str) -> String,
) -> String {
    let bucket = CalendarBucket::from_day_offset(day_offset);
    let format = bucket
        .translation_key()
        .map_or_else(|| NEXT_WEEK_FORMAT.to_owned(), format_for);
    format_dayjs(locale, &format, time)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u32, minute: u32) -> CalendarTime {
        CalendarTime {
            year: 2026,
            month: 11,
            day: 13,
            weekday: 5,
            hour,
            minute,
        }
    }

    #[test]
    fn buckets_match_the_dayjs_calendar_plugin() {
        assert_eq!(
            CalendarBucket::from_day_offset(-7),
            CalendarBucket::SameElse
        );
        assert_eq!(
            CalendarBucket::from_day_offset(-6),
            CalendarBucket::LastWeek
        );
        assert_eq!(
            CalendarBucket::from_day_offset(-2),
            CalendarBucket::LastWeek
        );
        assert_eq!(CalendarBucket::from_day_offset(-1), CalendarBucket::LastDay);
        assert_eq!(CalendarBucket::from_day_offset(0), CalendarBucket::SameDay);
        assert_eq!(CalendarBucket::from_day_offset(1), CalendarBucket::NextDay);
        assert_eq!(CalendarBucket::from_day_offset(6), CalendarBucket::NextWeek);
        assert_eq!(CalendarBucket::from_day_offset(7), CalendarBucket::SameElse);
    }

    #[test]
    fn formats_like_dayjs() {
        let time = at(15, 4);
        assert_eq!(
            format_dayjs("en", "[Today at] h:mm A", &time),
            "Today at 3:04 PM"
        );
        assert_eq!(
            format_dayjs("en", "[Last] dddd [at] h:mm A", &time),
            "Last Friday at 3:04 PM"
        );
        assert_eq!(
            format_dayjs("en", "MM/DD/YYYY h:mm A", &time),
            "11/13/2026 3:04 PM"
        );
        assert_eq!(
            format_dayjs("de", "[Letzten] dddd [um] HH:mm", &time),
            "Letzten Freitag um 15:04"
        );
        assert_eq!(
            format_dayjs("pt-BR", "[Hoje às] H:mm", &at(9, 5)),
            "Hoje às 9:05"
        );
        assert_eq!(format_dayjs("ja", "[今日] A h:mm", &time), "今日 午後 3:04");
        assert_eq!(
            format_dayjs("zh-CN", "YYYY/MM/DD A h:mm", &at(12, 30)),
            "2026/11/13 中午 12:30"
        );
        assert_eq!(format_dayjs("ar", "h:mm A", &at(12, 0)), "12:00 ص");
        assert_eq!(format_dayjs("ru", "h:mm A", &at(15, 0)), "3:00 дня");
        assert_eq!(format_dayjs("en", "h:mm a", &at(0, 0)), "12:00 am");
        assert_eq!(format_dayjs("en", "h:mma", &at(9, 0)), "9:00am");
    }

    #[test]
    fn month_and_weekday_names_follow_the_locale() {
        let time = at(15, 4);
        assert_eq!(
            format_dayjs("en", "dddd, MMMM D, YYYY h:mm A", &time),
            "Friday, November 13, 2026 3:04 PM"
        );
        assert_eq!(
            format_dayjs("en", "ddd, MMM D · h:mm A", &time),
            "Fri, Nov 13 · 3:04 PM"
        );
        assert_eq!(format_dayjs("de", "ddd, MMM D", &time), "Fr., Nov. 13");
        assert_eq!(format_dayjs("ru", "MMMM D, YYYY", &time), "ноябрь 13, 2026");
        assert_eq!(format_dayjs("ru", "D MMMM YYYY", &time), "13 ноября 2026");
        assert_eq!(format_dayjs("pl", "D MMMM", &time), "13 listopada");
        assert_eq!(format_dayjs("pl", "MMMM D", &time), "listopad 13");
    }

    #[test]
    fn brackets_and_unknown_letters_stay_literal() {
        let time = at(15, 4);
        assert_eq!(
            format_dayjs("fr", "[Aujourd'hui à] HH:mm", &time),
            "Aujourd'hui à 15:04"
        );
        assert_eq!(
            format_dayjs("sv", "[Igår kl.] HH:mm", &time),
            "Igår kl. 15:04"
        );
        assert_eq!(format_dayjs("en", "[]Y", &time), "[]Y");
    }

    #[test]
    fn next_week_uses_the_plugin_fallback() {
        let formatted = calendar_format("de", 3, &at(15, 4), |_key| unreachable!());
        assert_eq!(formatted, "Freitag at 3:04 PM");
    }
}
