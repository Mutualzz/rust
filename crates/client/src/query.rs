use std::any::Any;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type QueryData = Arc<dyn Any + Send + Sync>;

const DEFAULT_GC_TIME: Duration = Duration::from_secs(5 * 60);
const DEFAULT_RETRY: u32 = 3;
const RETRY_BASE: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueryKey(Vec<String>);

impl QueryKey {
    pub fn new<Part: Into<String>>(parts: impl IntoIterator<Item = Part>) -> Self {
        Self(parts.into_iter().map(Into::into).collect())
    }

    pub fn starts_with(&self, prefix: &[&str]) -> bool {
        prefix.len() <= self.0.len()
            && self
                .0
                .iter()
                .zip(prefix)
                .all(|(part, expected)| part == expected)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryOptions {
    pub stale_time: Duration,
    pub gc_time: Duration,
    pub retry: u32,
    pub refetch_after_error: bool,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            stale_time: Duration::ZERO,
            gc_time: DEFAULT_GC_TIME,
            retry: DEFAULT_RETRY,
            refetch_after_error: true,
        }
    }
}

impl QueryOptions {
    pub fn once() -> Self {
        Self {
            stale_time: Duration::MAX,
            gc_time: Duration::MAX,
            retry: 0,
            refetch_after_error: false,
        }
    }

    pub fn stale_after(stale_time: Duration) -> Self {
        Self {
            stale_time,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryState {
    pub has_data: bool,
    pub is_fetching: bool,
    pub error: Option<String>,
}

impl QueryState {
    pub fn is_loading(&self) -> bool {
        !self.has_data && self.is_fetching
    }

    pub fn is_error(&self) -> bool {
        self.error.is_some() && !self.is_fetching
    }

    pub fn is_settled(&self) -> bool {
        !self.is_fetching && (self.has_data || self.error.is_some())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchFailure {
    RetryAfter(Duration),
    GiveUp,
}

struct QueryEntry {
    data: Option<QueryData>,
    updated_at: Option<Instant>,
    error: Option<String>,
    fetching: bool,
    invalidated: bool,
    options: QueryOptions,
    last_used: Cell<Instant>,
    generation: u64,
}

impl QueryEntry {
    fn new(options: QueryOptions, now: Instant) -> Self {
        Self {
            data: None,
            updated_at: None,
            error: None,
            fetching: false,
            invalidated: false,
            options,
            last_used: Cell::new(now),
            generation: 0,
        }
    }

    fn is_stale(&self, now: Instant) -> bool {
        self.invalidated
            || self
                .updated_at
                .is_none_or(|updated_at| now.duration_since(updated_at) >= self.options.stale_time)
    }
}

#[derive(Default)]
pub struct QueryCache {
    entries: HashMap<QueryKey, QueryEntry>,
}

pub fn retry_delay(failed_attempts: u32) -> Duration {
    let factor = 1u32 << failed_attempts.saturating_sub(1).min(5);
    (RETRY_BASE * factor).min(RETRY_MAX)
}

impl QueryCache {
    pub fn begin_fetch_if_needed(
        &mut self,
        key: &QueryKey,
        options: QueryOptions,
        now: Instant,
    ) -> Option<u64> {
        let entry = self
            .entries
            .entry(key.clone())
            .or_insert_with(|| QueryEntry::new(options, now));
        entry.options = options;
        entry.last_used.set(now);
        let blocked_by_error = entry.error.is_some() && !entry.options.refetch_after_error;
        if entry.fetching || blocked_by_error || !entry.is_stale(now) {
            return None;
        }
        entry.fetching = true;
        entry.generation += 1;
        Some(entry.generation)
    }

    pub fn begin_refetch(&mut self, key: &QueryKey) -> Option<u64> {
        let entry = self.entries.get_mut(key)?;
        if entry.fetching {
            return None;
        }
        entry.fetching = true;
        entry.generation += 1;
        Some(entry.generation)
    }

    pub fn finish_success(
        &mut self,
        key: &QueryKey,
        generation: u64,
        data: QueryData,
        now: Instant,
    ) -> bool {
        let Some(entry) = self.entries.get_mut(key) else {
            return false;
        };
        if entry.generation != generation {
            return false;
        }
        entry.data = Some(data);
        entry.updated_at = Some(now);
        entry.error = None;
        entry.fetching = false;
        entry.invalidated = false;
        true
    }

    pub fn finish_error(
        &mut self,
        key: &QueryKey,
        generation: u64,
        error: String,
        failed_attempts: u32,
    ) -> FetchFailure {
        let Some(entry) = self.entries.get_mut(key) else {
            return FetchFailure::GiveUp;
        };
        if entry.generation != generation {
            return FetchFailure::GiveUp;
        }
        if failed_attempts <= entry.options.retry {
            return FetchFailure::RetryAfter(retry_delay(failed_attempts));
        }
        entry.error = Some(error);
        entry.fetching = false;
        FetchFailure::GiveUp
    }

    pub fn data(&self, key: &QueryKey, now: Instant) -> Option<&QueryData> {
        let entry = self.entries.get(key)?;
        entry.last_used.set(now);
        entry.data.as_ref()
    }

    pub fn data_ref<T: 'static>(&self, key: &QueryKey, now: Instant) -> Option<&T> {
        self.data(key, now)?.downcast_ref::<T>()
    }

    pub fn state(&self, key: &QueryKey) -> QueryState {
        self.entries
            .get(key)
            .map(|entry| QueryState {
                has_data: entry.data.is_some(),
                is_fetching: entry.fetching,
                error: entry.error.clone(),
            })
            .unwrap_or_default()
    }

    pub fn set_data(
        &mut self,
        key: &QueryKey,
        data: QueryData,
        options: QueryOptions,
        now: Instant,
    ) {
        let entry = self
            .entries
            .entry(key.clone())
            .or_insert_with(|| QueryEntry::new(options, now));
        entry.data = Some(data);
        entry.updated_at = Some(now);
        entry.error = None;
        entry.last_used.set(now);
    }

    pub fn replace_data(&mut self, key: &QueryKey, data: QueryData, now: Instant) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.data = Some(data);
            entry.updated_at = Some(now);
            entry.last_used.set(now);
        }
    }

    pub fn invalidate(&mut self, prefix: &[&str]) -> Vec<QueryKey> {
        self.entries
            .iter_mut()
            .filter(|(key, _entry)| key.starts_with(prefix))
            .map(|(key, entry)| {
                entry.invalidated = true;
                key.clone()
            })
            .collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn collect_garbage(&mut self, now: Instant) {
        self.entries.retain(|_key, entry| {
            entry.fetching || now.duration_since(entry.last_used.get()) < entry.options.gc_time
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> QueryKey {
        QueryKey::new(parts.iter().copied())
    }

    #[test]
    fn fresh_data_is_not_refetched_until_stale() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let options = QueryOptions {
            stale_time: Duration::from_secs(60),
            ..QueryOptions::default()
        };
        let profile = key(&["profile", "1"]);
        let generation = cache.begin_fetch_if_needed(&profile, options, now).unwrap();
        assert_eq!(cache.begin_fetch_if_needed(&profile, options, now), None);
        assert!(cache.state(&profile).is_loading());
        assert!(cache.finish_success(&profile, generation, Arc::new(5u32), now));
        assert_eq!(cache.data_ref::<u32>(&profile, now), Some(&5));
        assert_eq!(cache.begin_fetch_if_needed(&profile, options, now), None);
        let later = now + Duration::from_secs(61);
        assert!(
            cache
                .begin_fetch_if_needed(&profile, options, later)
                .is_some()
        );
        let state = cache.state(&profile);
        assert!(state.is_fetching && state.has_data && !state.is_loading());
    }

    #[test]
    fn errors_retry_with_backoff_then_give_up() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let options = QueryOptions {
            retry: 2,
            ..QueryOptions::default()
        };
        let user = key(&["user", "a"]);
        let generation = cache.begin_fetch_if_needed(&user, options, now).unwrap();
        assert_eq!(
            cache.finish_error(&user, generation, "boom".into(), 1),
            FetchFailure::RetryAfter(Duration::from_secs(1))
        );
        assert_eq!(
            cache.finish_error(&user, generation, "boom".into(), 2),
            FetchFailure::RetryAfter(Duration::from_secs(2))
        );
        assert_eq!(
            cache.finish_error(&user, generation, "boom".into(), 3),
            FetchFailure::GiveUp
        );
        assert!(cache.state(&user).is_error());
        assert!(cache.state(&user).is_settled());
    }

    #[test]
    fn once_queries_never_refetch_even_after_errors() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let expression = key(&["expression", "1"]);
        let generation = cache
            .begin_fetch_if_needed(&expression, QueryOptions::once(), now)
            .unwrap();
        assert_eq!(
            cache.finish_error(&expression, generation, "404".into(), 1),
            FetchFailure::GiveUp
        );
        let much_later = now + Duration::from_secs(60 * 60 * 24);
        assert_eq!(
            cache.begin_fetch_if_needed(&expression, QueryOptions::once(), much_later),
            None
        );
        assert!(cache.state(&expression).is_error());
    }

    #[test]
    fn invalidation_marks_matching_prefixes_stale() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let options = QueryOptions::stale_after(Duration::from_secs(600));
        let sessions = key(&["me-sessions"]);
        let other = key(&["user-connections"]);
        for query in [&sessions, &other] {
            let generation = cache.begin_fetch_if_needed(query, options, now).unwrap();
            cache.finish_success(query, generation, Arc::new(()), now);
        }
        assert_eq!(cache.invalidate(&["me-sessions"]), vec![sessions.clone()]);
        assert!(cache.begin_refetch(&sessions).is_some());
        assert_eq!(cache.begin_fetch_if_needed(&other, options, now), None);
    }

    #[test]
    fn stale_responses_from_older_fetches_are_ignored() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let query = key(&["profile", "1"]);
        let first = cache
            .begin_fetch_if_needed(&query, QueryOptions::default(), now)
            .unwrap();
        cache.finish_success(&query, first, Arc::new(1u8), now);
        let second = cache
            .begin_fetch_if_needed(&query, QueryOptions::default(), now)
            .unwrap();
        assert!(!cache.finish_success(&query, first, Arc::new(9u8), now));
        assert!(cache.finish_success(&query, second, Arc::new(2u8), now));
        assert_eq!(cache.data_ref::<u8>(&query, now), Some(&2));
    }

    #[test]
    fn unused_queries_are_collected_after_gc_time() {
        let mut cache = QueryCache::default();
        let now = Instant::now();
        let query = key(&["profile", "1"]);
        cache.set_data(&query, Arc::new(()), QueryOptions::default(), now);
        cache.collect_garbage(now + Duration::from_secs(60));
        assert!(cache.data(&query, now).is_some());
        cache.collect_garbage(now + DEFAULT_GC_TIME + Duration::from_secs(1));
        assert!(cache.data(&query, now).is_none());
    }
}
