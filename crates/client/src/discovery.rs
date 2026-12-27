use mutualzz_protocol::{Space, SpaceTrait};
use serde::Deserialize;

pub const EXPLORE_PAGE_SIZE: usize = 24;
pub const EXPLORE_SORTS: [&str; 3] = ["members", "online", "newest"];
pub const DEFAULT_EXPLORE_SORT: &str = "members";
pub const ANY_LANGUAGE: &str = "any";
pub const EXPLORE_VISIBLE_TRAIT_LIMIT: usize = 4;
pub const EXPLORE_VISIBLE_GAME_LIMIT: usize = 5;
pub const DISCOVERY_PITCH_MIN_LENGTH: usize = 20;
pub const DISCOVERY_PITCH_MAX_LENGTH: usize = 1000;
pub const EXPLORE_CARD_MIN_WIDTH: f32 = 280.0;
pub const ONBOARDING_DISCOVERY_QUERY_KEY: &str = "onboarding-discovery-spaces";
pub const ONBOARDING_DISCOVERY_LIMIT: usize = 10;
pub const ONBOARDING_SUGGESTED_SPACE_LIMIT: usize = 5;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverableSpace {
    #[serde(flatten)]
    pub space: Space,
    #[serde(default)]
    pub member_count: u64,
    #[serde(default)]
    pub online_count: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiscoverableSpacesPage {
    #[serde(default)]
    pub spaces: Vec<DiscoverableSpace>,
    #[serde(default)]
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SpaceDiscoveryRequirement {
    pub key: String,
    pub met: bool,
    #[serde(default)]
    pub current: Option<u64>,
    #[serde(default)]
    pub required: Option<u64>,
}

impl SpaceDiscoveryRequirement {
    pub fn label_key(&self) -> String {
        format!("space:discovery.requirements.{}", self.key)
    }

    pub fn progress(&self) -> Option<(u64, u64)> {
        if self.met {
            return None;
        }
        Some((self.current?, self.required?))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceDiscoveryApplication {
    pub id: String,
    pub space_id: String,
    pub pitch: String,
    pub status: String,
    #[serde(default)]
    pub staff_response: Option<String>,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceDiscoveryState {
    pub listed: bool,
    #[serde(default)]
    pub application: Option<SpaceDiscoveryApplication>,
    #[serde(default)]
    pub requirements: Vec<SpaceDiscoveryRequirement>,
    pub can_apply: bool,
    #[serde(default)]
    pub can_reapply_at: Option<String>,
}

impl SpaceDiscoveryState {
    pub fn status(&self) -> Option<&str> {
        self.application
            .as_ref()
            .map(|application| application.status.as_str())
    }

    pub fn staff_response(&self) -> Option<&str> {
        self.application
            .as_ref()
            .and_then(|application| application.staff_response.as_deref())
    }

    pub fn is_pending(&self) -> bool {
        self.status() == Some("pending")
    }

    pub fn is_listed(&self) -> bool {
        self.status() == Some("approved") && self.listed
    }

    pub fn description_key(&self) -> &'static str {
        if self.is_listed() {
            "space:discovery.listed"
        } else if self.is_pending() {
            "space:discovery.pending"
        } else {
            "space:discovery.description"
        }
    }
}

pub fn pitch_can_submit(pitch: &str) -> bool {
    pitch.trim().chars().count() >= DISCOVERY_PITCH_MIN_LENGTH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExploreFilters {
    pub query: String,
    pub sort: String,
    pub locale: Option<String>,
    pub space_trait: Option<SpaceTrait>,
    pub game_id: Option<String>,
    pub featured: bool,
}

impl ExploreFilters {
    pub fn new(featured: bool) -> Self {
        Self {
            query: String::new(),
            sort: DEFAULT_EXPLORE_SORT.to_owned(),
            locale: None,
            space_trait: None,
            game_id: None,
            featured,
        }
    }

    pub fn has_filters(&self) -> bool {
        !self.query.is_empty()
            || self.locale.is_some()
            || self.space_trait.is_some()
            || self.game_id.is_some()
    }

    pub fn key_parts(&self) -> Vec<String> {
        vec![
            "explore-spaces".to_owned(),
            self.query.clone(),
            self.sort.clone(),
            self.locale.clone().unwrap_or_default(),
            self.space_trait
                .as_ref()
                .map(|space_trait| space_trait.text.clone())
                .unwrap_or_default(),
            self.game_id.clone().unwrap_or_default(),
            self.featured.to_string(),
        ]
    }

    pub fn params(&self, offset: usize) -> Vec<(&'static str, String)> {
        let mut params: Vec<(&'static str, String)> = Vec::new();
        if !self.query.is_empty() {
            params.push(("query", self.query.clone()));
        }
        params.push(("sort", self.sort.clone()));
        if let Some(locale) = &self.locale {
            params.push(("locale", locale.clone()));
        }
        if let Some(space_trait) = &self.space_trait {
            params.push(("trait", space_trait.text.clone()));
        }
        if let Some(game_id) = &self.game_id {
            params.push(("gameId", game_id.clone()));
        }
        if self.featured {
            params.push(("featured", "true".to_owned()));
        }
        params.push(("offset", offset.to_string()));
        params.push(("limit", EXPLORE_PAGE_SIZE.to_string()));
        params
    }
}

pub fn suggested_spaces(
    page: &DiscoverableSpacesPage,
    is_member: impl Fn(&str) -> bool,
) -> Vec<&DiscoverableSpace> {
    page.spaces
        .iter()
        .filter(|discoverable| !is_member(&discoverable.space.id))
        .take(ONBOARDING_SUGGESTED_SPACE_LIMIT)
        .collect()
}

pub fn next_explore_offset(pages: &[DiscoverableSpacesPage]) -> Option<usize> {
    let last_page = pages.last()?;
    let loaded: usize = pages.iter().map(|page| page.spaces.len()).sum();
    (loaded < last_page.total && !last_page.spaces.is_empty()).then_some(loaded)
}

pub fn explore_grid_columns(width: f32, gap: f32) -> usize {
    if width <= 0.0 {
        return 1;
    }
    (((width + gap) / (EXPLORE_CARD_MIN_WIDTH + gap)).floor() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(count: usize, total: usize) -> DiscoverableSpacesPage {
        serde_json::from_value(serde_json::json!({
            "spaces": (0..count).map(|index| serde_json::json!({
                "id": index.to_string(),
                "name": "Space",
                "icon": null,
                "flags": "128",
                "traits": null,
                "gameIds": ["minecraft"],
                "memberCount": 12,
                "onlineCount": 3,
            })).collect::<Vec<_>>(),
            "total": total,
        }))
        .expect("page")
    }

    #[test]
    fn spaces_decode_with_their_counts() {
        let loaded = page(1, 1);
        let space = &loaded.spaces[0];
        assert_eq!(space.member_count, 12);
        assert_eq!(space.online_count, 3);
        assert_eq!(space.space.flag_bits(), 128);
        assert!(space.space.traits.is_empty());
        assert_eq!(space.space.game_ids, vec!["minecraft".to_owned()]);
    }

    #[test]
    fn suggested_spaces_skip_joined_ones_and_keep_five() {
        let loaded = page(10, 10);
        let suggested = suggested_spaces(&loaded, |space_id| space_id == "1" || space_id == "3");
        let ids: Vec<&str> = suggested
            .iter()
            .map(|discoverable| discoverable.space.id.as_str())
            .collect();
        assert_eq!(ids, vec!["0", "2", "4", "5", "6"]);
    }

    #[test]
    fn grid_fits_as_many_minimum_width_cards_as_possible() {
        assert_eq!(explore_grid_columns(0.0, 16.0), 1);
        assert_eq!(explore_grid_columns(200.0, 16.0), 1);
        assert_eq!(explore_grid_columns(576.0, 16.0), 2);
        assert_eq!(explore_grid_columns(575.0, 16.0), 1);
        assert_eq!(explore_grid_columns(1200.0, 16.0), 4);
    }

    #[test]
    fn next_offset_counts_every_loaded_space() {
        assert_eq!(next_explore_offset(&[]), None);
        assert_eq!(next_explore_offset(&[page(24, 30)]), Some(24));
        assert_eq!(next_explore_offset(&[page(24, 30), page(6, 30)]), None);
        assert_eq!(next_explore_offset(&[page(0, 30)]), None);
    }

    #[test]
    fn params_skip_empty_filters() {
        let mut filters = ExploreFilters::new(false);
        assert!(!filters.has_filters());
        let names: Vec<&str> = filters.params(0).iter().map(|(name, _)| *name).collect();
        assert_eq!(names, vec!["sort", "offset", "limit"]);
        filters.query = "cats".to_owned();
        filters.featured = true;
        filters.game_id = Some("minecraft".to_owned());
        assert!(filters.has_filters());
        let params = filters.params(24);
        assert!(params.contains(&("query", "cats".to_owned())));
        assert!(params.contains(&("featured", "true".to_owned())));
        assert!(params.contains(&("gameId", "minecraft".to_owned())));
        assert!(params.contains(&("offset", "24".to_owned())));
    }

    #[test]
    fn state_status_follows_the_application() {
        let state: SpaceDiscoveryState = serde_json::from_value(serde_json::json!({
            "listed": true,
            "application": {
                "id": "1",
                "spaceId": "2",
                "userId": "3",
                "pitch": "A great place",
                "status": "approved",
                "staffResponse": null,
                "reviewedAt": null,
                "createdAt": "2026-12-13T00:00:00.000Z",
            },
            "requirements": [
                { "key": "memberCount", "met": false, "current": 4, "required": 10 },
                { "key": "icon", "met": true },
            ],
            "canApply": false,
            "canReapplyAt": null,
        }))
        .expect("state");
        assert!(state.is_listed());
        assert!(!state.is_pending());
        assert_eq!(state.description_key(), "space:discovery.listed");
        assert_eq!(state.requirements[0].progress(), Some((4, 10)));
        assert_eq!(state.requirements[1].progress(), None);
        assert!(!pitch_can_submit("  too short  "));
        assert!(pitch_can_submit("This pitch is long enough"));
    }
}
