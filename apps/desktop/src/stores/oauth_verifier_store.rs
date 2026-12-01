use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::App;
use mutualzz_client::auth::OauthStart;
use serde::{Deserialize, Serialize};

use crate::stores::persisted;

const STORE_FILE: &str = "oauth-verifiers.json";
const MAX_AGE_MS: u64 = 30 * 60_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredVerifier {
    verifier: String,
    saved_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct OauthVerifiers(HashMap<String, StoredVerifier>);

impl OauthVerifiers {
    fn prune(&mut self, now: u64) {
        self.0
            .retain(|_state, stored| now.saturating_sub(stored.saved_at) < MAX_AGE_MS);
    }

    fn remember(&mut self, state: &str, verifier: &str, now: u64) {
        self.prune(now);
        self.0.insert(
            state.to_owned(),
            StoredVerifier {
                verifier: verifier.to_owned(),
                saved_at: now,
            },
        );
    }

    fn take(&mut self, state: &str, now: u64) -> Option<String> {
        self.prune(now);
        self.0.remove(state).map(|stored| stored.verifier)
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

pub fn open_sign_in(start: &OauthStart, cx: &mut App) {
    let mut verifiers: OauthVerifiers = persisted::load(STORE_FILE);
    verifiers.remember(&start.state, &start.verifier, now_ms());
    persisted::save(STORE_FILE, &verifiers);
    cx.open_url(&start.url);
}

pub fn take(state: &str) -> Option<String> {
    let mut verifiers: OauthVerifiers = persisted::load(STORE_FILE);
    let verifier = verifiers.take(state, now_ms())?;
    persisted::save(STORE_FILE, &verifiers);
    Some(verifier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verifier_is_used_once_and_only_for_its_state() {
        let mut verifiers = OauthVerifiers::default();
        verifiers.remember("app-1", "secret", 1_000);
        assert_eq!(verifiers.take("app-2", 1_000), None);
        assert_eq!(verifiers.take("app-1", 1_000), Some("secret".to_owned()));
        assert_eq!(verifiers.take("app-1", 1_000), None);
    }

    #[test]
    fn old_verifiers_expire() {
        let mut verifiers = OauthVerifiers::default();
        verifiers.remember("app-1", "secret", 1_000);
        assert_eq!(verifiers.take("app-1", 1_000 + MAX_AGE_MS), None);
    }
}
