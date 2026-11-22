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
}
