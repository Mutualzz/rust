use serde::Deserialize;

const MAX_SHOWN_COUNT: u64 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffQueue {
    Reports,
    Appeals,
    Support,
    Applications,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StaffQueueCounts {
    pub reports: u64,
    pub appeals: u64,
    pub support: u64,
    pub applications: u64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct StaffQueueCountsResponse {
    pub counts: StaffQueueCounts,
}

impl StaffQueueCounts {
    pub fn get(&self, queue: StaffQueue) -> u64 {
        match queue {
            StaffQueue::Reports => self.reports,
            StaffQueue::Appeals => self.appeals,
            StaffQueue::Support => self.support,
            StaffQueue::Applications => self.applications,
        }
    }
}

pub fn format_queue_count(count: u64) -> String {
    if count > MAX_SHOWN_COUNT {
        format!("{MAX_SHOWN_COUNT}+")
    } else {
        count.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_stop_at_ninety_nine() {
        assert_eq!(format_queue_count(99), "99");
        assert_eq!(format_queue_count(100), "99+");
    }

    #[test]
    fn missing_queues_count_as_empty() {
        let counts: StaffQueueCounts =
            serde_json::from_value(serde_json::json!({ "reports": 2 })).expect("counts");
        assert_eq!(counts.get(StaffQueue::Reports), 2);
        assert_eq!(counts.get(StaffQueue::Applications), 0);
    }
}
