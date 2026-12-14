use mutualzz_i18n::t_count;

pub const SLOWMODE_OPTIONS_SECONDS: [u32; 14] = [
    0, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21600,
];

pub fn format_slowmode_duration(seconds: u32) -> String {
    if seconds >= 3600 && seconds.is_multiple_of(3600) {
        return t_count("common:duration.hours", i64::from(seconds / 3600), &[]);
    }
    if seconds >= 60 && seconds.is_multiple_of(60) {
        return t_count("common:duration.minutes", i64::from(seconds / 60), &[]);
    }
    t_count("common:duration.seconds", i64::from(seconds), &[])
}

pub fn format_slowmode_countdown(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn retry_after_seconds(error: &anyhow::Error) -> Option<u64> {
    crate::rest::rest_error(error)?
        .field("retryAfter")?
        .parse::<u64>()
        .ok()
        .filter(|seconds| *seconds > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_pads_minutes_and_seconds() {
        assert_eq!(format_slowmode_countdown(5), "0:05");
        assert_eq!(format_slowmode_countdown(125), "2:05");
        assert_eq!(format_slowmode_countdown(3725), "1:02:05");
    }

    #[test]
    fn retry_after_reads_the_field_error() {
        let error = anyhow::Error::new(crate::rest::RestError {
            message: "Slowmode is on.".to_owned(),
            errors: vec![crate::rest::RestFieldError {
                path: "retryAfter".to_owned(),
                message: "12".to_owned(),
            }],
            status: Some(429),
        });
        assert_eq!(retry_after_seconds(&error), Some(12));
        assert_eq!(retry_after_seconds(&anyhow::anyhow!("other")), None);
    }
}
