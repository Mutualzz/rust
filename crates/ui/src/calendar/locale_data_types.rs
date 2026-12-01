#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternPart {
    Literal(&'static str),
    Year,
    Month,
    MonthTwoDigit,
    MonthName([&'static str; 12]),
    Day,
    DayTwoDigit,
    Weekday([&'static str; 7]),
    Hour,
    Minute,
    DayPeriod([&'static str; 2]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarLocale {
    pub tag: &'static str,
    pub week_start: u8,
    pub twelve_hour: bool,
    pub digits: [&'static str; 10],
    pub month_long: [&'static str; 12],
    pub month_short: [&'static str; 12],
    pub weekday_narrow: [&'static str; 7],
    pub weekday_long: [&'static str; 7],
    pub day_periods: [&'static str; 2],
    pub month_year: &'static [PatternPart],
    pub year: &'static [PatternPart],
    pub full_date: &'static [PatternPart],
    pub numeric_date: &'static [PatternPart],
    pub numeric_time_12: &'static [PatternPart],
    pub numeric_time_23: &'static [PatternPart],
    pub numeric_date_time_12: &'static [PatternPart],
    pub numeric_date_time_23: &'static [PatternPart],
}
