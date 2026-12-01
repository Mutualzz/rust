use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

pub fn with_time(date: NaiveDate, hours: u32, minutes: u32) -> NaiveDateTime {
    date.and_time(NaiveTime::from_hms_opt(hours, minutes, 0).unwrap_or(NaiveTime::MIN))
}

pub fn is_time_range_disabled(
    start: NaiveDateTime,
    end: NaiveDateTime,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
) -> bool {
    min.is_some_and(|min| end < min) || max.is_some_and(|max| start > max)
}

pub fn twelve_hour_options() -> [u32; 12] {
    std::array::from_fn(|index| if index == 0 { 12 } else { index as u32 })
}

pub fn twenty_four_hour_options() -> [u32; 24] {
    std::array::from_fn(|index| index as u32)
}

pub fn to_hours_24(hour_option: u32, twelve_hour: bool, is_pm: bool) -> u32 {
    if twelve_hour {
        hour_option % 12 + if is_pm { 12 } else { 0 }
    } else {
        hour_option
    }
}

pub fn next_enabled_index(disabled: &[bool], current: usize, key: &str) -> Option<Option<usize>> {
    let enabled = |index: &usize| !disabled[*index];
    let next = match key {
        "down" => (current + 1..disabled.len()).find(enabled),
        "up" => (0..current).rev().find(enabled),
        "home" => (0..disabled.len()).find(enabled),
        "end" => (0..disabled.len()).rev().find(enabled),
        _ => return None,
    };
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hours: u32, minutes: u32) -> NaiveDateTime {
        with_time(
            NaiveDate::from_ymd_opt(2026, 11, 27).expect("valid date"),
            hours,
            minutes,
        )
    }

    #[test]
    fn disables_only_ranges_entirely_outside() {
        let min = Some(at(14, 26));
        assert!(is_time_range_disabled(at(13, 0), at(13, 59), min, None));
        assert!(!is_time_range_disabled(at(14, 0), at(14, 59), min, None));
        let max = Some(at(18, 0));
        assert!(is_time_range_disabled(at(18, 1), at(18, 1), None, max));
        let next_day = NaiveDate::from_ymd_opt(2026, 11, 28)
            .expect("valid date")
            .and_time(NaiveTime::MIN);
        assert!(!is_time_range_disabled(next_day, next_day, min, None));
    }

    #[test]
    fn maps_twelve_hour_options() {
        assert_eq!(twelve_hour_options()[0], 12);
        assert_eq!(twelve_hour_options()[11], 11);
        assert_eq!(to_hours_24(12, true, false), 0);
        assert_eq!(to_hours_24(12, true, true), 12);
        assert_eq!(to_hours_24(5, true, true), 17);
        assert_eq!(to_hours_24(5, false, true), 5);
    }

    #[test]
    fn keyboard_skips_disabled_and_stops_at_the_ends() {
        let disabled = [true, false, true, false, false];
        assert_eq!(next_enabled_index(&disabled, 1, "down"), Some(Some(3)));
        assert_eq!(next_enabled_index(&disabled, 3, "up"), Some(Some(1)));
        assert_eq!(next_enabled_index(&disabled, 1, "up"), Some(None));
        assert_eq!(next_enabled_index(&disabled, 4, "down"), Some(None));
        assert_eq!(next_enabled_index(&disabled, 4, "home"), Some(Some(1)));
        assert_eq!(next_enabled_index(&disabled, 1, "end"), Some(Some(4)));
        assert_eq!(next_enabled_index(&disabled, 1, "left"), None);
    }
}
