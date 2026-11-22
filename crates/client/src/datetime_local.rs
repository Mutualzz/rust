use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};

const DATETIME_LOCAL_FORMAT: &str = "%Y-%m-%dT%H:%M";

pub fn to_datetime_local(iso: &str) -> String {
    DateTime::parse_from_rfc3339(iso)
        .map(|date| {
            date.with_timezone(&Local)
                .format(DATETIME_LOCAL_FORMAT)
                .to_string()
        })
        .unwrap_or_default()
}

pub fn parse_datetime_local(value: &str) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(value, DATETIME_LOCAL_FORMAT).ok()?;
    let local = Local.from_local_datetime(&naive).earliest()?;
    Some(local.with_timezone(&Utc))
}

pub fn iso_string(date: DateTime<Utc>) -> String {
    date.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

pub fn from_datetime_local(value: &str) -> Option<String> {
    parse_datetime_local(value).map(iso_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip_through_local_time() {
        let target = from_datetime_local("2026-12-24T18:30").unwrap();
        assert!(target.ends_with(".000Z"));
        assert_eq!(to_datetime_local(&target), "2026-12-24T18:30");
        assert_eq!(to_datetime_local("not a date"), "");
        assert_eq!(from_datetime_local("2026-12"), None);
    }
}
