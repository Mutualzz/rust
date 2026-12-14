use mutualzz_protocol::{
    BitfieldValue, SPACE_FLAG_ARCHIVED, SPACE_FLAG_DISCOVERABLE, SPACE_FLAG_LOCKDOWN,
    SPACE_FLAG_LOCKED, SPACE_FLAG_NSFW, SPACE_FLAG_NSFW_LOCKED, SPACE_FLAG_OFFICIAL,
    SPACE_FLAG_PARTNERED, SPACE_FLAG_VERIFIED, Space,
};
use serde::Deserialize;

use super::{ANY_FLAG, StaffPerson};

pub const VANITY_MAX_LENGTH: usize = 32;

pub const SPACE_FLAGS: [(&str, u64); 9] = [
    ("Verified", SPACE_FLAG_VERIFIED),
    ("Official", SPACE_FLAG_OFFICIAL),
    ("Archived", SPACE_FLAG_ARCHIVED),
    ("Locked", SPACE_FLAG_LOCKED),
    ("Nsfw", SPACE_FLAG_NSFW),
    ("Lockdown", SPACE_FLAG_LOCKDOWN),
    ("Partnered", SPACE_FLAG_PARTNERED),
    ("Discoverable", SPACE_FLAG_DISCOVERABLE),
    ("NsfwLocked", SPACE_FLAG_NSFW_LOCKED),
];

pub const STAFF_TOGGLEABLE_SPACE_FLAGS: [(&str, u64); 4] = [
    ("Verified", SPACE_FLAG_VERIFIED),
    ("Official", SPACE_FLAG_OFFICIAL),
    ("Partnered", SPACE_FLAG_PARTNERED),
    ("Discoverable", SPACE_FLAG_DISCOVERABLE),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSpace {
    #[serde(flatten)]
    pub space: Space,
    #[serde(default)]
    pub member_count: i64,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub owner: Option<StaffPerson>,
}

impl StaffSpace {
    pub fn flag_names(&self) -> Vec<&'static str> {
        let flags = self.space.flag_bits();
        SPACE_FLAGS
            .iter()
            .filter(|(_name, bit)| flags & bit != 0)
            .map(|(name, _bit)| *name)
            .collect()
    }

    pub fn owner_name(&self) -> Option<&str> {
        self.owner
            .as_ref()
            .map(StaffPerson::display_name)
            .or(self.space.owner_id.as_deref())
    }

    pub fn vanity_path(&self) -> Option<String> {
        self.space
            .vanity_code
            .as_ref()
            .map(|code| format!("/invite/{code}"))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StaffSpaceResponse {
    pub space: StaffSpace,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSpacesPage {
    pub spaces: Vec<StaffSpace>,
    pub has_more: bool,
}

impl StaffSpacesPage {
    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| self.spaces.last().map(|entry| entry.space.id.clone()))
            .flatten()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSpaceFlags {
    pub space_id: String,
    pub flags: BitfieldValue,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSpaceNsfw {
    pub space_id: String,
    pub nsfw: bool,
    pub flags: BitfieldValue,
}

pub fn staff_space_list_fields(query: &str, flag: &str, before: Option<&str>) -> serde_json::Value {
    let mut fields = serde_json::Map::new();
    let query = query.trim();
    if !query.is_empty() {
        fields.insert("query".to_owned(), query.into());
    }
    if flag != ANY_FLAG {
        fields.insert("flag".to_owned(), flag.into());
    }
    if let Some(before) = before {
        fields.insert("before".to_owned(), before.into());
    }
    fields.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_fields_leave_out_empty_filters() {
        assert_eq!(
            staff_space_list_fields("  ", ANY_FLAG, None),
            serde_json::json!({})
        );
        assert_eq!(
            staff_space_list_fields(" rust ", "Official", Some("7")),
            serde_json::json!({ "query": "rust", "flag": "Official", "before": "7" })
        );
    }

    #[test]
    fn staff_spaces_flatten_the_space() {
        let space: StaffSpace = serde_json::from_value(serde_json::json!({
            "id": "1",
            "name": "Rust",
            "icon": null,
            "description": null,
            "ownerId": "2",
            "flags": "64",
            "vanityCode": "rust",
            "memberCount": 5,
            "createdAt": "2026-11-28T00:00:00.000+00:00",
            "owner": { "id": "2", "username": "bob", "globalName": null, "avatar": null },
        }))
        .expect("staff space");
        assert_eq!(space.space.vanity_code.as_deref(), Some("rust"));
        assert_eq!(space.space.flag_bits(), SPACE_FLAG_PARTNERED);
        assert_eq!(space.member_count, 5);
        assert_eq!(space.flag_names(), vec!["Partnered"]);
        assert_eq!(space.owner_name(), Some("bob"));
        assert_eq!(space.vanity_path().as_deref(), Some("/invite/rust"));
        assert_eq!(space.owner.expect("owner").display_name().to_owned(), "bob");
    }
}
