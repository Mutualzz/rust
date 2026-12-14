use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const EPOCH_MILLISECONDS: u64 = 1_735_737_360_000;
const TIMESTAMP_SHIFT: u32 = 22;
const INCREMENT_MASK: u64 = 0xFFF;

static INCREMENT: AtomicU64 = AtomicU64::new(0);

pub fn generate_snowflake() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default();
    let increment = INCREMENT.fetch_add(1, Ordering::Relaxed) & INCREMENT_MASK;
    ((now.saturating_sub(EPOCH_MILLISECONDS) << TIMESTAMP_SHIFT) | increment).to_string()
}

pub fn snowflake_timestamp_ms(id: &str) -> Option<i64> {
    let value = id.parse::<u64>().ok()?;
    i64::try_from((value >> TIMESTAMP_SHIFT) + EPOCH_MILLISECONDS).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snowflakes_are_unique_numbers() {
        let first = generate_snowflake();
        let second = generate_snowflake();
        assert_ne!(first, second);
        assert!(first.parse::<u64>().is_ok());
    }

    #[test]
    fn snowflake_timestamps_round_trip() {
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or_default();
        let timestamp = snowflake_timestamp_ms(&generate_snowflake()).unwrap_or_default();
        assert!((timestamp - before).abs() < 1_000);
        assert_eq!(snowflake_timestamp_ms("not-a-number"), None);
    }
}
