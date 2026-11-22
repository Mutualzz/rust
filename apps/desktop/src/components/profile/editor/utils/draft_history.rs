use std::time::{Duration, Instant};

const HISTORY_LIMIT: usize = 100;
const COALESCE_WINDOW: Duration = Duration::from_millis(400);

pub struct DraftHistory<Draft> {
    past: Vec<Draft>,
    present: Option<Draft>,
    future: Vec<Draft>,
    last_change_at: Option<Instant>,
}

impl<Draft: Clone + PartialEq> DraftHistory<Draft> {
    pub fn new(initial: Option<Draft>) -> Self {
        Self {
            past: Vec::new(),
            present: initial,
            future: Vec::new(),
            last_change_at: None,
        }
    }

    pub fn present(&self) -> Option<&Draft> {
        self.present.as_ref()
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn set(&mut self, next: Draft, now: Instant) {
        if self.present.as_ref() == Some(&next) {
            return;
        }
        let coalesce = self
            .last_change_at
            .is_some_and(|last_change_at| now.duration_since(last_change_at) < COALESCE_WINDOW);
        if let Some(present) = self.present.take()
            && !coalesce
        {
            self.past.push(present);
            if self.past.len() > HISTORY_LIMIT {
                self.past.remove(0);
            }
        }
        self.present = Some(next);
        self.future.clear();
        self.last_change_at = Some(now);
    }

    pub fn update(&mut self, now: Instant, change: impl FnOnce(&mut Draft)) {
        let Some(mut next) = self.present.clone() else {
            return;
        };
        change(&mut next);
        self.set(next, now);
    }

    pub fn reset(&mut self, draft: Option<Draft>) {
        self.past.clear();
        self.future.clear();
        self.present = draft;
        self.last_change_at = None;
    }

    pub fn undo(&mut self) {
        let Some(previous) = self.past.pop() else {
            return;
        };
        if let Some(present) = self.present.replace(previous) {
            self.future.insert(0, present);
        }
        self.last_change_at = None;
    }

    pub fn redo(&mut self) {
        if self.future.is_empty() {
            return;
        }
        let next = self.future.remove(0);
        if let Some(present) = self.present.replace(next) {
            self.past.push(present);
        }
        self.last_change_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_inside_the_window_coalesce_into_one_step() {
        let start = Instant::now();
        let mut history = DraftHistory::new(Some(0));
        history.set(1, start);
        history.set(2, start + Duration::from_millis(100));
        history.set(3, start + Duration::from_millis(800));
        assert_eq!(history.present(), Some(&3));
        history.undo();
        assert_eq!(history.present(), Some(&2));
        history.undo();
        assert_eq!(history.present(), Some(&0));
        assert!(!history.can_undo());
        history.redo();
        assert_eq!(history.present(), Some(&2));
        assert!(history.can_redo());
    }

    #[test]
    fn setting_after_undo_clears_the_redo_stack_and_equal_values_are_ignored() {
        let start = Instant::now();
        let mut history = DraftHistory::new(Some(0));
        history.set(1, start);
        history.undo();
        history.set(0, start + Duration::from_secs(1));
        assert!(history.can_redo());
        history.set(5, start + Duration::from_secs(2));
        assert!(!history.can_redo());
    }

    #[test]
    fn history_is_capped() {
        let start = Instant::now();
        let mut history = DraftHistory::new(Some(0));
        for step in 1..=150 {
            history.set(step, start + Duration::from_secs(step as u64));
        }
        let mut undone = 0;
        while history.can_undo() {
            history.undo();
            undone += 1;
        }
        assert_eq!(undone, HISTORY_LIMIT);
    }
}
