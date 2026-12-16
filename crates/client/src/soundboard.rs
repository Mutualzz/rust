use std::collections::HashMap;

use mutualzz_protocol::{EXPRESSION_TYPE_SOUND, Expression};
use serde::{Deserialize, Serialize};

use crate::permissions::{
    PERMISSION_USE_EXTERNAL_SOUNDS, PERMISSION_USE_SOUNDBOARD, has_permission,
};
use crate::state::ClientState;

pub const SOUNDBOARD_RECENT_PLAYS_LIMIT: usize = 100;
pub const SOUNDBOARD_SHORTLIST_SIZE: usize = 6;
pub const DEFAULT_SOUNDBOARD_VOLUME: u32 = 100;
pub const MAX_SOUNDBOARD_VOLUME: u32 = 100;
pub const SOUNDBOARD_SOUNDS_QUERY_KEY: &str = "soundboard-sounds";
pub const SOUNDBOARD_TOP_QUERY_KEY: &str = "soundboard-top";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SoundboardSettings {
    pub soundboard_volume: u32,
    pub soundboard_muted_by_user: Vec<String>,
    pub soundboard_recent_plays: Vec<String>,
}

impl Default for SoundboardSettings {
    fn default() -> Self {
        Self {
            soundboard_volume: DEFAULT_SOUNDBOARD_VOLUME,
            soundboard_muted_by_user: Vec::new(),
            soundboard_recent_plays: Vec::new(),
        }
    }
}

impl SoundboardSettings {
    pub fn set_volume(&mut self, volume: f32) {
        self.soundboard_volume = volume.round().clamp(0.0, MAX_SOUNDBOARD_VOLUME as f32) as u32;
    }

    pub fn volume_factor(&self) -> f32 {
        self.soundboard_volume.min(MAX_SOUNDBOARD_VOLUME) as f32 / MAX_SOUNDBOARD_VOLUME as f32
    }

    pub fn output_volume(&self, sound_volume: f32) -> f32 {
        (sound_volume.clamp(0.0, 1.0) * self.volume_factor()).min(1.0)
    }

    pub fn is_user_muted(&self, user_id: &str) -> bool {
        self.soundboard_muted_by_user
            .iter()
            .any(|muted_user_id| muted_user_id == user_id)
    }

    pub fn toggle_user_muted(&mut self, user_id: &str) -> bool {
        if self.is_user_muted(user_id) {
            self.soundboard_muted_by_user
                .retain(|muted_user_id| muted_user_id != user_id);
            return false;
        }
        self.soundboard_muted_by_user.push(user_id.to_owned());
        true
    }

    pub fn should_play(&self, sender_id: &str) -> bool {
        self.soundboard_volume > 0 && !self.is_user_muted(sender_id)
    }

    pub fn record_play(&mut self, sound_id: &str) {
        self.soundboard_recent_plays.push(sound_id.to_owned());
        let overflow = self
            .soundboard_recent_plays
            .len()
            .saturating_sub(SOUNDBOARD_RECENT_PLAYS_LIMIT);
        self.soundboard_recent_plays.drain(..overflow);
    }

    pub fn frequent_sound_ids(&self) -> Vec<String> {
        let total = self.soundboard_recent_plays.len() as f64;
        let mut order: Vec<&str> = Vec::new();
        let mut scores: HashMap<&str, f64> = HashMap::new();
        for (index, sound_id) in self.soundboard_recent_plays.iter().enumerate() {
            let recency_weight = 1.0 + (index as f64 + 1.0) / total;
            let score = scores.entry(sound_id.as_str()).or_insert_with(|| {
                order.push(sound_id.as_str());
                0.0
            });
            *score += recency_weight;
        }
        order.sort_by(|first, second| scores[second].total_cmp(&scores[first]));
        order.into_iter().map(str::to_owned).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundboardAccess {
    pub can_use_soundboard: bool,
    pub can_use_external: bool,
}

pub fn soundboard_access(state: &ClientState, channel_id: &str) -> SoundboardAccess {
    let in_space = state
        .channels
        .get(channel_id)
        .and_then(|channel| channel.space_id.as_deref())
        .is_some();
    if !in_space {
        return SoundboardAccess {
            can_use_soundboard: true,
            can_use_external: true,
        };
    }
    let bits = state.own_channel_permissions(channel_id).unwrap_or(0);
    SoundboardAccess {
        can_use_soundboard: has_permission(bits, PERMISSION_USE_SOUNDBOARD),
        can_use_external: has_permission(bits, PERMISSION_USE_EXTERNAL_SOUNDS),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundboardNotice {
    NoPermission,
    UndeafenToPlay,
    SpaceMuted,
}

impl SoundboardNotice {
    pub fn pick(access: SoundboardAccess, deafened: bool, space_muted: bool) -> Option<Self> {
        if !access.can_use_soundboard {
            Some(Self::NoPermission)
        } else if deafened {
            Some(Self::UndeafenToPlay)
        } else if space_muted {
            Some(Self::SpaceMuted)
        } else {
            None
        }
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::NoPermission => "chat:voice.soundboard.noPermission",
            Self::UndeafenToPlay => "chat:voice.soundboard.undeafenToPlay",
            Self::SpaceMuted => "chat:voice.soundboard.spaceMuted",
        }
    }
}

pub fn soundboard_sounds(state: &ClientState, query: &str) -> Vec<Expression> {
    let own_user_id = state.own_user_id();
    let query = query.trim().to_lowercase();
    let space_sounds = state
        .spaces
        .iter()
        .flat_map(|space| space.expressions.iter().flatten());
    let mut seen = std::collections::HashSet::new();
    state
        .expressions
        .iter()
        .chain(space_sounds)
        .filter(|expression| {
            expression.expression_type == EXPRESSION_TYPE_SOUND
                && (expression.space_id.is_some()
                    || expression.author_id.is_some() && expression.author_id == own_user_id)
                && (query.is_empty() || expression.name.to_lowercase().contains(&query))
        })
        .filter(|expression| seen.insert(expression.id.clone()))
        .cloned()
        .collect()
}

pub fn is_sound_locked(
    sound: &Expression,
    current_space_id: Option<&str>,
    can_use_external: bool,
) -> bool {
    current_space_id.is_some_and(|space_id| {
        sound.space_id.as_deref().unwrap_or_default() != space_id && !can_use_external
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundSectionKind {
    Favorites,
    Frequent,
    Top,
    Space(String),
    Personal,
}

impl SoundSectionKind {
    pub fn id(&self) -> String {
        match self {
            Self::Favorites => "favorites".to_owned(),
            Self::Frequent => "frequent".to_owned(),
            Self::Top => "top".to_owned(),
            Self::Space(space_id) => space_id.clone(),
            Self::Personal => "@me".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundSection {
    pub kind: SoundSectionKind,
    pub sounds: Vec<Expression>,
    pub locked: bool,
}

pub struct SoundSectionsInput<'a> {
    pub query: &'a str,
    pub current_space_id: Option<&'a str>,
    pub favorite_sound_ids: &'a [String],
    pub frequent_sound_ids: &'a [String],
    pub top_sound_ids: &'a [String],
    pub can_use_external: bool,
}

fn by_name(first: &Expression, second: &Expression) -> std::cmp::Ordering {
    first.name.to_lowercase().cmp(&second.name.to_lowercase())
}

pub fn soundboard_sections(state: &ClientState, input: &SoundSectionsInput) -> Vec<SoundSection> {
    let sounds = soundboard_sounds(state, input.query);
    let searching = !input.query.trim().is_empty();
    let pick = |sound_ids: &[String], limit: Option<usize>| -> Vec<Expression> {
        sound_ids
            .iter()
            .filter_map(|sound_id| sounds.iter().find(|sound| &sound.id == sound_id).cloned())
            .take(limit.unwrap_or(usize::MAX))
            .collect()
    };
    let space_name = |space_id: &str| {
        state
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| space.name.to_lowercase())
            .unwrap_or_default()
    };
    let space_section = |space_id: &str| {
        let mut space_sounds: Vec<Expression> = sounds
            .iter()
            .filter(|sound| sound.space_id.as_deref() == Some(space_id))
            .cloned()
            .collect();
        space_sounds.sort_by(by_name);
        SoundSection {
            kind: SoundSectionKind::Space(space_id.to_owned()),
            sounds: space_sounds,
            locked: input.current_space_id != Some(space_id) && !input.can_use_external,
        }
    };

    let mut space_ids: Vec<String> = Vec::new();
    for sound in &sounds {
        if let Some(space_id) = sound.space_id.as_ref()
            && !space_ids.contains(space_id)
        {
            space_ids.push(space_id.clone());
        }
    }
    space_ids.sort_by_key(|space_id| space_name(space_id));

    let mut sections = Vec::new();
    if !searching {
        sections.push(SoundSection {
            kind: SoundSectionKind::Favorites,
            sounds: pick(input.favorite_sound_ids, None),
            locked: false,
        });
        sections.push(SoundSection {
            kind: SoundSectionKind::Frequent,
            sounds: pick(input.frequent_sound_ids, Some(SOUNDBOARD_SHORTLIST_SIZE)),
            locked: false,
        });
        if input
            .current_space_id
            .is_some_and(|space_id| state.spaces.iter().any(|space| space.id == space_id))
        {
            sections.push(SoundSection {
                kind: SoundSectionKind::Top,
                sounds: pick(input.top_sound_ids, Some(SOUNDBOARD_SHORTLIST_SIZE)),
                locked: false,
            });
        }
    }
    if let Some(current_space_id) = input.current_space_id
        && space_ids
            .iter()
            .any(|space_id| space_id == current_space_id)
    {
        sections.push(space_section(current_space_id));
    }
    let mut personal: Vec<Expression> = sounds
        .iter()
        .filter(|sound| sound.space_id.is_none())
        .cloned()
        .collect();
    personal.sort_by(by_name);
    sections.push(SoundSection {
        kind: SoundSectionKind::Personal,
        sounds: personal,
        locked: input.current_space_id.is_some() && !input.can_use_external,
    });
    for space_id in &space_ids {
        if input.current_space_id != Some(space_id.as_str()) {
            sections.push(space_section(space_id));
        }
    }
    sections.retain(|section| !section.sounds.is_empty());
    sections
}

impl ClientState {
    pub fn merge_soundboard_sounds(&mut self, sounds: Vec<Expression>) {
        for sound in sounds {
            self.add_expression(sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_is_clamped_and_scales_the_sound() {
        let mut settings = SoundboardSettings::default();
        assert_eq!(settings.soundboard_volume, 100);
        settings.set_volume(140.0);
        assert_eq!(settings.soundboard_volume, 100);
        settings.set_volume(49.6);
        assert_eq!(settings.soundboard_volume, 50);
        assert!((settings.output_volume(0.5) - 0.25).abs() < f32::EPSILON);
        settings.set_volume(-3.0);
        assert!(!settings.should_play("2"));
    }

    #[test]
    fn muting_a_user_toggles() {
        let mut settings = SoundboardSettings::default();
        assert!(settings.toggle_user_muted("2"));
        assert!(!settings.should_play("2"));
        assert!(settings.should_play("3"));
        assert!(!settings.toggle_user_muted("2"));
        assert!(settings.should_play("2"));
    }

    #[test]
    fn recent_plays_keep_the_last_hundred() {
        let mut settings = SoundboardSettings::default();
        for index in 0..120 {
            settings.record_play(&index.to_string());
        }
        assert_eq!(settings.soundboard_recent_plays.len(), 100);
        assert_eq!(settings.soundboard_recent_plays[0], "20");
    }

    #[test]
    fn frequent_sounds_weigh_recent_plays_higher() {
        let mut settings = SoundboardSettings::default();
        for sound_id in ["a", "b", "a", "c", "b"] {
            settings.record_play(sound_id);
        }
        assert_eq!(settings.frequent_sound_ids(), vec!["b", "a", "c"]);
    }

    #[test]
    fn settings_load_with_defaults() {
        let settings: SoundboardSettings =
            serde_json::from_value(serde_json::json!({ "soundboardMutedByUser": ["2"] })).unwrap();
        assert_eq!(settings.soundboard_volume, 100);
        assert!(settings.is_user_muted("2"));
    }

    fn sound(id: &str, name: &str, space_id: Option<&str>) -> serde_json::Value {
        serde_json::json!({
            "id": id, "type": 2, "name": name, "assetHash": "hash", "authorId": "1",
            "spaceId": space_id, "animated": false
        })
    }

    fn state_with_sounds() -> ClientState {
        let mut state = ClientState::default();
        state.current_user =
            serde_json::from_value(serde_json::json!({ "id": "1", "username": "me" })).ok();
        for (space_id, name) in [("7", "Beta"), ("8", "Alpha")] {
            state
                .apply(crate::GatewayEvent::Dispatch {
                    name: "SPACE_CREATE".to_owned(),
                    sequence: None,
                    data: serde_json::json!({ "id": space_id, "name": name, "icon": null, "ownerId": "1", "channels": [] }),
                })
                .unwrap();
        }
        let sounds = [
            sound("1", "zap", None),
            sound("2", "airhorn", None),
            sound("3", "bell", Some("7")),
            sound("4", "drum", Some("8")),
        ];
        state.merge_soundboard_sounds(
            sounds
                .into_iter()
                .map(|value| serde_json::from_value(value).unwrap())
                .collect(),
        );
        state
    }

    fn section_ids(sections: &[SoundSection]) -> Vec<(String, Vec<String>, bool)> {
        sections
            .iter()
            .map(|section| {
                (
                    section.kind.id(),
                    section
                        .sounds
                        .iter()
                        .map(|sound| sound.id.clone())
                        .collect(),
                    section.locked,
                )
            })
            .collect()
    }

    #[test]
    fn sections_follow_the_electron_order() {
        let state = state_with_sounds();
        let favorites = vec!["4".to_owned(), "missing".to_owned()];
        let frequent = vec!["1".to_owned()];
        let top = vec!["3".to_owned()];
        let sections = soundboard_sections(
            &state,
            &SoundSectionsInput {
                query: "",
                current_space_id: Some("7"),
                favorite_sound_ids: &favorites,
                frequent_sound_ids: &frequent,
                top_sound_ids: &top,
                can_use_external: false,
            },
        );
        assert_eq!(
            section_ids(&sections),
            vec![
                ("favorites".to_owned(), vec!["4".to_owned()], false),
                ("frequent".to_owned(), vec!["1".to_owned()], false),
                ("top".to_owned(), vec!["3".to_owned()], false),
                ("7".to_owned(), vec!["3".to_owned()], false),
                ("@me".to_owned(), vec!["2".to_owned(), "1".to_owned()], true),
                ("8".to_owned(), vec!["4".to_owned()], true),
            ]
        );
        assert!(is_sound_locked(&sections[0].sounds[0], Some("7"), false));
        assert!(!is_sound_locked(&sections[0].sounds[0], None, false));
    }

    #[test]
    fn searching_hides_the_shortlists() {
        let state = state_with_sounds();
        let sections = soundboard_sections(
            &state,
            &SoundSectionsInput {
                query: " AIR ",
                current_space_id: None,
                favorite_sound_ids: &["2".to_owned()],
                frequent_sound_ids: &[],
                top_sound_ids: &[],
                can_use_external: true,
            },
        );
        assert_eq!(
            section_ids(&sections),
            vec![("@me".to_owned(), vec!["2".to_owned()], false)]
        );
    }

    #[test]
    fn notices_follow_priority() {
        let allowed = SoundboardAccess {
            can_use_soundboard: true,
            can_use_external: true,
        };
        assert_eq!(SoundboardNotice::pick(allowed, false, false), None);
        assert_eq!(
            SoundboardNotice::pick(allowed, true, true),
            Some(SoundboardNotice::UndeafenToPlay)
        );
        assert_eq!(
            SoundboardNotice::pick(
                SoundboardAccess {
                    can_use_soundboard: false,
                    ..allowed
                },
                true,
                false
            ),
            Some(SoundboardNotice::NoPermission)
        );
    }
}
