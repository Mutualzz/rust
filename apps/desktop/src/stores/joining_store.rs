use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::routes::login::JoiningSpace;
use crate::stores::persisted;

const STORE_FILE: &str = "joining.json";
const MAX_AGE_MS: u64 = 15 * 60_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Joining {
    pub code: String,
    pub space: Option<JoiningSpace>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredJoining {
    joining: Option<Joining>,
    saved_at: u64,
}

impl StoredJoining {
    fn current(self, now: u64) -> Option<Joining> {
        self.joining
            .filter(|_joining| now.saturating_sub(self.saved_at) < MAX_AGE_MS)
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

pub fn load() -> Option<Joining> {
    persisted::load::<StoredJoining>(STORE_FILE).current(now_ms())
}

pub fn save(joining: Option<Joining>) {
    persisted::save(
        STORE_FILE,
        &StoredJoining {
            joining,
            saved_at: now_ms(),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored() -> StoredJoining {
        StoredJoining {
            joining: Some(Joining {
                code: "abc123".to_owned(),
                space: Some(JoiningSpace {
                    name: "Space".to_owned(),
                    icon_url: None,
                }),
            }),
            saved_at: 1_000,
        }
    }

    #[test]
    fn a_pending_invite_survives_until_it_expires() {
        let joining = stored().current(1_000 + MAX_AGE_MS - 1);
        assert_eq!(
            joining.map(|joining| joining.code),
            Some("abc123".to_owned())
        );
        assert_eq!(stored().current(1_000 + MAX_AGE_MS), None);
    }

    #[test]
    fn a_stored_invite_reads_back() {
        let contents = serde_json::to_string(&stored()).expect("serializes");
        let read: StoredJoining = serde_json::from_str(&contents).expect("parses");
        assert_eq!(read.joining, stored().joining);
    }
}
