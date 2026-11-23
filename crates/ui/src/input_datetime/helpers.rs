use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeSegment {
    Month,
    Day,
    Year,
    Hour,
    Minute,
    Meridiem,
}

pub const SEGMENTS: [DateTimeSegment; 6] = [
    DateTimeSegment::Month,
    DateTimeSegment::Day,
    DateTimeSegment::Year,
    DateTimeSegment::Hour,
    DateTimeSegment::Minute,
    DateTimeSegment::Meridiem,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meridiem {
    Am,
    Pm,
}

impl Meridiem {
    pub fn label(self) -> &'static str {
        match self {
            Self::Am => "AM",
            Self::Pm => "PM",
        }
    }
}

struct NumericRange {
    minimum: u32,
    maximum: u32,
    digits: usize,
}

fn numeric_range(segment: DateTimeSegment) -> Option<NumericRange> {
    let (minimum, maximum, digits) = match segment {
        DateTimeSegment::Month => (1, 12, 2),
        DateTimeSegment::Day => (1, 31, 2),
        DateTimeSegment::Year => (1, 9999, 4),
        DateTimeSegment::Hour => (1, 12, 2),
        DateTimeSegment::Minute => (0, 59, 2),
        DateTimeSegment::Meridiem => return None,
    };
    Some(NumericRange {
        minimum,
        maximum,
        digits,
    })
}

pub const TIME_SEGMENTS: [DateTimeSegment; 3] = [
    DateTimeSegment::Hour,
    DateTimeSegment::Minute,
    DateTimeSegment::Meridiem,
];

pub const DATE_SEGMENTS: [DateTimeSegment; 3] = [
    DateTimeSegment::Month,
    DateTimeSegment::Day,
    DateTimeSegment::Year,
];

pub fn neighbour_segment_in(
    segments: &[DateTimeSegment],
    segment: DateTimeSegment,
    forward: bool,
) -> Option<DateTimeSegment> {
    let index = segments
        .iter()
        .position(|candidate| *candidate == segment)
        .unwrap_or(0);
    if forward {
        segments.get(index + 1).copied()
    } else {
        index
            .checked_sub(1)
            .and_then(|previous| segments.get(previous).copied())
    }
}

pub fn separator_after(segment: DateTimeSegment) -> &'static str {
    match segment {
        DateTimeSegment::Month | DateTimeSegment::Day => "/",
        DateTimeSegment::Year => ", ",
        DateTimeSegment::Hour => ":",
        DateTimeSegment::Minute => " ",
        DateTimeSegment::Meridiem => "",
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DateTimeFields {
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub year: Option<u32>,
    pub hour: Option<u32>,
    pub minute: Option<u32>,
    pub meridiem: Option<Meridiem>,
}

impl DateTimeFields {
    pub fn from_value(value: NaiveDateTime) -> Self {
        let mut fields = Self::default();
        fields.set_date(value.date());
        fields.set_time(value.time());
        fields
    }

    pub fn set_date(&mut self, date: NaiveDate) {
        self.month = Some(date.month());
        self.day = Some(date.day());
        self.year = u32::try_from(date.year()).ok();
    }

    pub fn set_time(&mut self, time: NaiveTime) {
        let (is_pm, hour) = time.hour12();
        self.hour = Some(hour);
        self.minute = Some(time.minute());
        self.meridiem = Some(if is_pm { Meridiem::Pm } else { Meridiem::Am });
    }

    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(i32::try_from(self.year?).ok()?, self.month?, self.day?)
    }

    pub fn hour24(&self) -> Option<u32> {
        let offset = match self.meridiem? {
            Meridiem::Am => 0,
            Meridiem::Pm => 12,
        };
        Some(self.hour? % 12 + offset)
    }

    pub fn time(&self) -> Option<NaiveTime> {
        NaiveTime::from_hms_opt(self.hour24()?, self.minute?, 0)
    }

    pub fn value(&self) -> Option<NaiveDateTime> {
        Some(self.date()?.and_time(self.time()?))
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn numeric(&self, segment: DateTimeSegment) -> Option<u32> {
        match segment {
            DateTimeSegment::Month => self.month,
            DateTimeSegment::Day => self.day,
            DateTimeSegment::Year => self.year,
            DateTimeSegment::Hour => self.hour,
            DateTimeSegment::Minute => self.minute,
            DateTimeSegment::Meridiem => None,
        }
    }

    fn set_numeric(&mut self, segment: DateTimeSegment, value: Option<u32>) {
        match segment {
            DateTimeSegment::Month => self.month = value,
            DateTimeSegment::Day => self.day = value,
            DateTimeSegment::Year => self.year = value,
            DateTimeSegment::Hour => self.hour = value,
            DateTimeSegment::Minute => self.minute = value,
            DateTimeSegment::Meridiem => {}
        }
    }

    pub fn segment_text(&self, segment: DateTimeSegment, typed: Option<&str>) -> String {
        if let Some(typed) = typed.filter(|typed| !typed.is_empty()) {
            let width = numeric_range(segment).map_or(0, |range| range.digits);
            return format!("{typed:0>width$}");
        }
        match segment {
            DateTimeSegment::Meridiem => self
                .meridiem
                .map_or_else(|| "--".to_owned(), |meridiem| meridiem.label().to_owned()),
            DateTimeSegment::Year => self
                .year
                .map_or_else(|| "yyyy".to_owned(), |year| format!("{year:04}")),
            _ => match self.numeric(segment) {
                Some(value) => format!("{value:02}"),
                None => match segment {
                    DateTimeSegment::Month => "mm".to_owned(),
                    DateTimeSegment::Day => "dd".to_owned(),
                    _ => "--".to_owned(),
                },
            },
        }
    }

    pub fn is_segment_filled(&self, segment: DateTimeSegment) -> bool {
        match segment {
            DateTimeSegment::Meridiem => self.meridiem.is_some(),
            _ => self.numeric(segment).is_some(),
        }
    }

    pub fn clear_segment(&mut self, segment: DateTimeSegment) {
        match segment {
            DateTimeSegment::Meridiem => self.meridiem = None,
            _ => self.set_numeric(segment, None),
        }
    }

    pub fn step(&mut self, segment: DateTimeSegment, up: bool, now: NaiveDateTime) {
        let Some(range) = numeric_range(segment) else {
            self.meridiem = Some(match (self.meridiem, up) {
                (Some(Meridiem::Am), _) => Meridiem::Pm,
                (Some(Meridiem::Pm), _) => Meridiem::Am,
                (None, true) => Meridiem::Am,
                (None, false) => Meridiem::Pm,
            });
            return;
        };
        let next = match self.numeric(segment) {
            None if segment == DateTimeSegment::Year => u32::try_from(now.year()).unwrap_or(1),
            None if up => range.minimum,
            None => range.maximum,
            Some(current) if up && current >= range.maximum => range.minimum,
            Some(current) if up => current + 1,
            Some(current) if current <= range.minimum => range.maximum,
            Some(current) => current - 1,
        };
        self.set_numeric(segment, Some(next));
    }

    pub fn type_digit(&mut self, segment: DateTimeSegment, digit: u32, typed: &mut String) -> bool {
        let Some(range) = numeric_range(segment) else {
            return false;
        };
        typed.push(char::from_digit(digit, 10).unwrap_or('0'));
        if typed.len() > range.digits {
            typed.clear();
            typed.push(char::from_digit(digit, 10).unwrap_or('0'));
        }
        let mut value: u32 = typed.parse().unwrap_or(0);
        if value > range.maximum {
            typed.clear();
            typed.push(char::from_digit(digit, 10).unwrap_or('0'));
            value = digit;
        }
        self.set_numeric(segment, (value >= range.minimum).then_some(value));
        let advance = typed.len() >= range.digits || value * 10 > range.maximum;
        if advance {
            typed.clear();
        }
        advance
    }

    pub fn type_meridiem(&mut self, character: char) -> bool {
        let meridiem = match character.to_ascii_lowercase() {
            'a' => Meridiem::Am,
            'p' => Meridiem::Pm,
            _ => return false,
        };
        self.meridiem = Some(meridiem);
        true
    }
}

pub fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

pub fn add_months(month: NaiveDate, delta: i32) -> NaiveDate {
    let total = month.year() * 12 + month.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1)
        .unwrap_or(month)
}

pub fn calendar_days(month: NaiveDate) -> Vec<NaiveDate> {
    let first = first_of_month(month);
    let leading = first.weekday().num_days_from_sunday() as i64;
    let start = first - chrono::Duration::days(leading);
    (0..42)
        .map(|offset| start + chrono::Duration::days(offset))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 19)
            .unwrap()
            .and_hms_opt(22, 30, 0)
            .unwrap()
    }

    #[test]
    fn date_only_navigation_stops_at_the_year() {
        assert_eq!(
            neighbour_segment_in(&DATE_SEGMENTS, DateTimeSegment::Day, true),
            Some(DateTimeSegment::Year)
        );
        assert_eq!(
            neighbour_segment_in(&DATE_SEGMENTS, DateTimeSegment::Year, true),
            None
        );
        assert_eq!(
            neighbour_segment_in(&SEGMENTS, DateTimeSegment::Year, true),
            Some(DateTimeSegment::Hour)
        );
        assert_eq!(
            neighbour_segment_in(&DATE_SEGMENTS, DateTimeSegment::Month, false),
            None
        );
    }

    #[test]
    fn typing_advances_like_chromium() {
        let mut fields = DateTimeFields::default();
        let mut typed = String::new();
        assert!(!fields.type_digit(DateTimeSegment::Month, 1, &mut typed));
        assert!(fields.type_digit(DateTimeSegment::Month, 1, &mut typed));
        assert_eq!(fields.month, Some(11));
        assert!(fields.type_digit(DateTimeSegment::Day, 4, &mut typed));
        assert_eq!(fields.day, Some(4));
        for digit in [2, 0, 2] {
            assert!(!fields.type_digit(DateTimeSegment::Year, digit, &mut typed));
        }
        assert!(fields.type_digit(DateTimeSegment::Year, 6, &mut typed));
        assert!(fields.type_digit(DateTimeSegment::Hour, 9, &mut typed));
        assert!(!fields.type_digit(DateTimeSegment::Minute, 3, &mut typed));
        assert!(fields.type_digit(DateTimeSegment::Minute, 0, &mut typed));
        assert!(fields.type_meridiem('p'));
        assert_eq!(
            fields.value(),
            NaiveDate::from_ymd_opt(2026, 11, 4)
                .unwrap()
                .and_hms_opt(21, 30, 0)
        );
    }

    #[test]
    fn stepping_wraps_and_starts_from_the_ends() {
        let mut fields = DateTimeFields::default();
        fields.step(DateTimeSegment::Month, true, now());
        assert_eq!(fields.month, Some(1));
        fields.step(DateTimeSegment::Month, false, now());
        assert_eq!(fields.month, Some(12));
        fields.step(DateTimeSegment::Month, true, now());
        assert_eq!(fields.month, Some(1));
        fields.step(DateTimeSegment::Year, false, now());
        assert_eq!(fields.year, Some(2026));
        fields.step(DateTimeSegment::Minute, false, now());
        assert_eq!(fields.minute, Some(59));
        fields.step(DateTimeSegment::Meridiem, true, now());
        assert_eq!(fields.meridiem, Some(Meridiem::Am));
    }

    #[test]
    fn values_round_trip_and_invalid_dates_are_empty() {
        let fields = DateTimeFields::from_value(now());
        assert_eq!(fields.hour, Some(10));
        assert_eq!(fields.meridiem, Some(Meridiem::Pm));
        assert_eq!(fields.value(), Some(now()));
        let mut invalid = fields;
        invalid.month = Some(2);
        invalid.day = Some(31);
        assert_eq!(invalid.value(), None);
        assert_eq!(
            DateTimeFields::default().segment_text(DateTimeSegment::Year, None),
            "yyyy"
        );
        assert_eq!(fields.segment_text(DateTimeSegment::Month, Some("1")), "01");
    }

    #[test]
    fn calendar_starts_on_sunday() {
        let days = calendar_days(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
        assert_eq!(days.len(), 42);
        assert_eq!(days[0], NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
        let march = calendar_days(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(march[0], NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        assert_eq!(
            add_months(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), -1),
            NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
        );
    }
}
