pub mod creator;
pub mod raster;
pub mod timing;

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use mutualzz_protocol::{ApiCosmetic, CosmeticStatus};

pub const COSMETIC_CACHE_LIFETIME: Duration = Duration::from_secs(10 * 60);
pub const COSMETIC_RETRY_AFTER_ERROR: Duration = Duration::from_secs(30);
pub const COSMETIC_BATCH_DELAY: Duration = Duration::from_millis(30);
pub const COSMETIC_MAX_BATCH_SIZE: usize = 100;

#[derive(Debug, Default)]
pub struct CosmeticCache {
    cosmetics: HashMap<String, Option<ApiCosmetic>>,
    fetched_at: HashMap<String, Instant>,
    pending: Vec<String>,
    pending_set: HashSet<String>,
    in_flight: HashSet<String>,
}

impl CosmeticCache {
    pub fn get(&self, cosmetic_id: &str) -> Option<&ApiCosmetic> {
        self.cosmetics.get(cosmetic_id).and_then(Option::as_ref)
    }

    pub fn needs_request(&self, cosmetic_id: &str, now: Instant) -> bool {
        let fresh = self.fetched_at.get(cosmetic_id).is_some_and(|fetched_at| {
            now.saturating_duration_since(*fetched_at) < COSMETIC_CACHE_LIFETIME
        });
        !fresh && !self.pending_set.contains(cosmetic_id) && !self.in_flight.contains(cosmetic_id)
    }

    pub fn request(&mut self, cosmetic_id: &str, now: Instant) -> bool {
        if !self.needs_request(cosmetic_id, now) {
            return false;
        }
        self.pending_set.insert(cosmetic_id.to_owned());
        self.pending.push(cosmetic_id.to_owned());
        true
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn take_batch(&mut self) -> Vec<String> {
        let size = self.pending.len().min(COSMETIC_MAX_BATCH_SIZE);
        let batch: Vec<String> = self.pending.drain(..size).collect();
        for cosmetic_id in &batch {
            self.pending_set.remove(cosmetic_id);
            self.in_flight.insert(cosmetic_id.clone());
        }
        batch
    }

    pub fn finish_success(&mut self, batch: &[String], cosmetics: Vec<ApiCosmetic>, now: Instant) {
        let mut found: HashMap<String, ApiCosmetic> = cosmetics
            .into_iter()
            .map(|cosmetic| (cosmetic.id.clone(), cosmetic))
            .collect();
        for cosmetic_id in batch {
            self.in_flight.remove(cosmetic_id);
            self.cosmetics
                .insert(cosmetic_id.clone(), found.remove(cosmetic_id));
            self.fetched_at.insert(cosmetic_id.clone(), now);
        }
    }

    pub fn finish_error(&mut self, batch: &[String], now: Instant) {
        let retry_at = now
            .checked_sub(COSMETIC_CACHE_LIFETIME - COSMETIC_RETRY_AFTER_ERROR)
            .unwrap_or(now);
        for cosmetic_id in batch {
            self.in_flight.remove(cosmetic_id);
            self.fetched_at.insert(cosmetic_id.clone(), retry_at);
        }
    }

    pub fn upsert(&mut self, cosmetic: ApiCosmetic, now: Instant) {
        let cosmetic_id = cosmetic.id.clone();
        let active = cosmetic.status == CosmeticStatus::Active;
        self.cosmetics
            .insert(cosmetic_id.clone(), active.then_some(cosmetic));
        self.fetched_at.insert(cosmetic_id, now);
    }

    pub fn remove(&mut self, cosmetic_id: &str, now: Instant) {
        self.cosmetics.insert(cosmetic_id.to_owned(), None);
        self.fetched_at.insert(cosmetic_id.to_owned(), now);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CosmeticAnimationMode {
    #[default]
    Always,
    Hover,
    Never,
}

pub const COSMETIC_ANIMATION_MODES: [CosmeticAnimationMode; 3] = [
    CosmeticAnimationMode::Always,
    CosmeticAnimationMode::Hover,
    CosmeticAnimationMode::Never,
];

impl CosmeticAnimationMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "hover" => Self::Hover,
            "never" => Self::Never,
            _ => Self::Always,
        }
    }

    pub fn value(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Hover => "hover",
            Self::Never => "never",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Always => "settings:accessibility.cosmeticAnimationModes.always",
            Self::Hover => "settings:accessibility.cosmeticAnimationModes.hover",
            Self::Never => "settings:accessibility.cosmeticAnimationModes.never",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cosmetic(cosmetic_id: &str, status: CosmeticStatus) -> ApiCosmetic {
        serde_json::from_value(serde_json::json!({
            "id": cosmetic_id,
            "authorId": "1",
            "kind": "decoration",
            "name": "Ring",
            "spec": { "layers": [] },
            "visibility": "public",
            "status": match status { CosmeticStatus::Removed => "removed", _ => "active" },
        }))
        .unwrap()
    }

    #[test]
    fn batches_dedupe_and_cache_misses_as_none() {
        let now = Instant::now();
        let mut cache = CosmeticCache::default();
        assert!(cache.request("1", now));
        assert!(!cache.request("1", now));
        assert!(cache.request("2", now));
        let batch = cache.take_batch();
        assert_eq!(batch, ["1", "2"]);
        assert!(!cache.request("1", now));
        cache.finish_success(&batch, vec![cosmetic("1", CosmeticStatus::Active)], now);
        assert!(cache.get("1").is_some());
        assert!(cache.get("2").is_none());
        assert!(!cache.request("2", now));
        assert!(cache.request("2", now + COSMETIC_CACHE_LIFETIME));
    }

    #[test]
    fn errors_retry_after_thirty_seconds_and_removed_cosmetics_hide() {
        let now = Instant::now() + COSMETIC_CACHE_LIFETIME;
        let mut cache = CosmeticCache::default();
        cache.request("1", now);
        let batch = cache.take_batch();
        cache.finish_error(&batch, now);
        assert!(!cache.request("1", now));
        assert!(cache.request("1", now + COSMETIC_RETRY_AFTER_ERROR));
        cache.upsert(cosmetic("3", CosmeticStatus::Removed), now);
        assert!(cache.get("3").is_none());
    }

    #[test]
    fn unknown_modes_fall_back_to_always() {
        assert_eq!(
            CosmeticAnimationMode::parse("hover"),
            CosmeticAnimationMode::Hover
        );
        assert_eq!(
            CosmeticAnimationMode::parse("sometimes"),
            CosmeticAnimationMode::Always
        );
        for mode in COSMETIC_ANIMATION_MODES {
            assert_eq!(CosmeticAnimationMode::parse(mode.value()), mode);
        }
    }
}
