use std::collections::HashMap;

use mutualzz_protocol::{VoiceState, VoiceStateSyncPayload};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceStateTransition {
    pub user_id: String,
    pub previous_channel_id: Option<String>,
    pub channel_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VoiceStates {
    states: HashMap<String, VoiceState>,
}

impl VoiceStates {
    pub fn get(&self, user_id: &str) -> Option<&VoiceState> {
        self.states.get(user_id)
    }

    pub fn all(&self) -> impl Iterator<Item = &VoiceState> {
        self.states.values()
    }

    pub fn upsert(&mut self, mut state: VoiceState) {
        match self.states.get(&state.user_id) {
            Some(existing) => {
                if state.joined_at.is_none() {
                    state.joined_at = existing.joined_at;
                }
                if state.client.is_none() && state.channel_id.is_some() {
                    state.client = existing.client.clone();
                }
            }
            None => {
                state.joined_at = state.joined_at.or(state.updated_at);
            }
        }
        self.states.insert(state.user_id.clone(), state);
    }

    pub fn replace(&mut self, states: Vec<VoiceState>) {
        let next_ids: Vec<String> = states.iter().map(|state| state.user_id.clone()).collect();
        for state in states {
            self.upsert(state);
        }
        self.states
            .retain(|user_id, _state| next_ids.contains(user_id));
    }

    pub fn remove(&mut self, user_id: &str) {
        self.states.remove(user_id);
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }

    pub fn by_channel(&self, channel_id: &str) -> Vec<&VoiceState> {
        let mut states: Vec<&VoiceState> = self
            .states
            .values()
            .filter(|state| state.channel_id.as_deref() == Some(channel_id))
            .collect();
        states.sort_by_key(|state| (state.joined_at.unwrap_or(0), state.user_id.clone()));
        states
    }

    pub fn by_space(&self, space_id: Option<&str>) -> Vec<&VoiceState> {
        self.states
            .values()
            .filter(|state| state.space_id.as_deref() == space_id)
            .collect()
    }

    pub fn apply_update(&mut self, state: VoiceState) -> Option<VoiceStateTransition> {
        let existing = self.states.get(&state.user_id);
        let older = state.channel_id.is_some()
            && matches!(
                (state.updated_at, existing.and_then(|existing| existing.updated_at)),
                (Some(updated_at), Some(existing_updated_at)) if updated_at < existing_updated_at
            );
        if older {
            return None;
        }
        let transition = VoiceStateTransition {
            user_id: state.user_id.clone(),
            previous_channel_id: existing.and_then(|existing| existing.channel_id.clone()),
            channel_id: state.channel_id.clone(),
        };
        if state.channel_id.is_none() {
            self.remove(&state.user_id);
        } else {
            self.upsert(state);
        }
        Some(transition)
    }

    pub fn apply_sync(&mut self, payload: VoiceStateSyncPayload) {
        let synced: Vec<String> = payload
            .states
            .iter()
            .map(|state| state.user_id.clone())
            .collect();
        for state in payload.states {
            self.upsert(state);
        }
        let channel_id = payload.channel_id;
        self.states.retain(|user_id, state| {
            state.channel_id.as_deref() != Some(channel_id.as_str()) || synced.contains(user_id)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(user_id: &str, channel_id: Option<&str>, updated_at: i64) -> VoiceState {
        VoiceState {
            user_id: user_id.to_owned(),
            space_id: Some("space".to_owned()),
            channel_id: channel_id.map(str::to_owned),
            self_mute: false,
            self_deaf: false,
            self_video: false,
            self_stream: false,
            space_mute: false,
            space_deaf: false,
            session_id: "session".to_owned(),
            updated_at: Some(updated_at),
            joined_at: None,
            client: Some("desktop".to_owned()),
        }
    }

    #[test]
    fn upsert_keeps_join_time_and_client_from_partial_updates() {
        let mut states = VoiceStates::default();
        states.upsert(state("1", Some("voice"), 10));
        assert_eq!(states.get("1").unwrap().joined_at, Some(10));
        let mut partial = state("1", Some("voice"), 20);
        partial.client = None;
        states.upsert(partial);
        let stored = states.get("1").unwrap();
        assert_eq!(stored.joined_at, Some(10));
        assert_eq!(stored.client.as_deref(), Some("desktop"));
    }

    #[test]
    fn updates_ignore_older_joins_and_remove_on_leave() {
        let mut states = VoiceStates::default();
        let joined = states.apply_update(state("1", Some("voice"), 20)).unwrap();
        assert_eq!(joined.previous_channel_id, None);
        assert!(states.apply_update(state("1", Some("other"), 10)).is_none());
        assert_eq!(
            states.get("1").unwrap().channel_id.as_deref(),
            Some("voice")
        );
        let left = states.apply_update(state("1", None, 5)).unwrap();
        assert_eq!(left.previous_channel_id.as_deref(), Some("voice"));
        assert!(states.get("1").is_none());
    }

    #[test]
    fn channel_members_are_sorted_by_join_time() {
        let mut states = VoiceStates::default();
        states.upsert(state("late", Some("voice"), 30));
        states.upsert(state("early", Some("voice"), 10));
        states.upsert(state("elsewhere", Some("other"), 5));
        let members: Vec<&str> = states
            .by_channel("voice")
            .iter()
            .map(|state| state.user_id.as_str())
            .collect();
        assert_eq!(members, vec!["early", "late"]);
    }

    #[test]
    fn sync_removes_members_missing_from_the_channel() {
        let mut states = VoiceStates::default();
        states.upsert(state("stays", Some("voice"), 10));
        states.upsert(state("gone", Some("voice"), 10));
        states.upsert(state("other", Some("elsewhere"), 10));
        states.apply_sync(VoiceStateSyncPayload {
            channel_id: "voice".to_owned(),
            states: vec![state("stays", Some("voice"), 20)],
        });
        assert!(states.get("stays").is_some());
        assert!(states.get("gone").is_none());
        assert!(states.get("other").is_some());
    }

    #[test]
    fn replace_drops_states_not_in_the_snapshot() {
        let mut states = VoiceStates::default();
        states.upsert(state("old", Some("voice"), 10));
        states.replace(vec![state("new", Some("voice"), 10)]);
        assert!(states.get("old").is_none());
        assert!(states.get("new").is_some());
    }
}
