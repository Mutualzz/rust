use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MEMBER_SWEEP_INTERVAL: Duration = Duration::from_secs(5 * 60);
pub const IDLE_EVICTION: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct MemberAccess {
    last_accessed: RefCell<HashMap<String, HashMap<String, Instant>>>,
}

impl MemberAccess {
    pub fn touch(&self, space_id: &str, user_id: &str) {
        self.touch_at(space_id, user_id, Instant::now());
    }

    pub fn touch_at(&self, space_id: &str, user_id: &str, accessed_at: Instant) {
        self.last_accessed
            .borrow_mut()
            .entry(space_id.to_owned())
            .or_default()
            .insert(user_id.to_owned(), accessed_at);
    }

    pub fn forget(&self, space_id: &str, user_id: &str) {
        if let Some(space) = self.last_accessed.borrow_mut().get_mut(space_id) {
            space.remove(user_id);
        }
    }

    pub fn forget_space(&self, space_id: &str) {
        self.last_accessed.borrow_mut().remove(space_id);
    }

    pub fn clear(&self) {
        self.last_accessed.borrow_mut().clear();
    }

    pub fn accessed_since(&self, space_id: &str, user_id: &str, cutoff: Instant) -> bool {
        self.last_accessed
            .borrow()
            .get(space_id)
            .and_then(|space| space.get(user_id))
            .is_some_and(|accessed_at| *accessed_at > cutoff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_is_tracked_per_space_and_forgotten() {
        let access = MemberAccess::default();
        let start = Instant::now();
        access.touch_at("space", "user", start + Duration::from_secs(5));
        assert!(access.accessed_since("space", "user", start));
        assert!(!access.accessed_since("other", "user", start));
        assert!(!access.accessed_since("space", "user", start + Duration::from_secs(5)));
        access.forget("space", "user");
        assert!(!access.accessed_since("space", "user", start));
        access.touch_at("space", "user", start + Duration::from_secs(5));
        access.forget_space("space");
        assert!(!access.accessed_since("space", "user", start));
    }
}
