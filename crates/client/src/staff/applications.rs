use mutualzz_protocol::{BitfieldValue, Space};
use serde::Deserialize;

use super::StaffPerson;

pub const PARTNER_PITCH_MIN_LENGTH: usize = 20;
pub const PARTNER_PITCH_MAX_LENGTH: usize = 1000;
pub const APPLICATION_RESPONSE_MAX_LENGTH: usize = 512;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartnerApplication {
    pub id: String,
    pub space_id: String,
    pub pitch: String,
    pub status: String,
    #[serde(default)]
    pub staff_response: Option<String>,
    pub created_at: String,
}

impl PartnerApplication {
    pub fn is_pending(&self) -> bool {
        self.status == "pending"
    }

    pub fn is_rejected(&self) -> bool {
        self.status == "rejected"
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceVanityInfo {
    pub uses: u64,
    #[serde(default)]
    pub application: Option<PartnerApplication>,
    #[serde(default)]
    pub can_reapply_at: Option<String>,
}

impl SpaceVanityInfo {
    pub fn can_apply(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        if self
            .application
            .as_ref()
            .is_some_and(PartnerApplication::is_pending)
        {
            return false;
        }
        self.can_reapply_at
            .as_deref()
            .and_then(|date| chrono::DateTime::parse_from_rfc3339(date).ok())
            .is_none_or(|date| now > date)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffApplication {
    #[serde(flatten)]
    pub application: PartnerApplication,
    pub space: StaffApplicationSpace,
    pub user: StaffPerson,
    #[serde(default)]
    pub reviewed_by: Option<StaffPerson>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffApplicationSpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
    #[serde(default)]
    pub member_count: i64,
}

impl StaffApplicationSpace {
    pub fn flag_bits(&self) -> u64 {
        self.flags.as_ref().map_or(0, BitfieldValue::bits)
    }

    pub fn as_space(&self) -> Space {
        Space {
            id: self.id.clone(),
            name: self.name.clone(),
            description: None,
            theme_id: None,
            theme: None,
            icon: self.icon.clone(),
            owner_id: None,
            channels: None,
            roles: None,
            members: None,
            expressions: None,
            flags: self.flags.clone(),
            vanity_code: None,
            vanity_channel_id: None,
            system_channel_id: None,
            system_channel_flags: None,
            nsfw: None,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffApplicationsPage {
    pub applications: Vec<StaffApplication>,
    pub has_more: bool,
}

impl StaffApplicationsPage {
    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| {
                self.applications
                    .last()
                    .map(|entry| entry.application.id.clone())
            })
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vanity_info(status: &str, can_reapply_at: Option<&str>) -> SpaceVanityInfo {
        serde_json::from_value(serde_json::json!({
            "nonce": "1",
            "ok": true,
            "uses": 3,
            "application": {
                "id": "1",
                "spaceId": "2",
                "userId": "3",
                "pitch": "A space about rust",
                "status": status,
                "staffResponse": null,
                "reviewedAt": null,
                "createdAt": "2026-11-28T00:00:00.000Z",
            },
            "canReapplyAt": can_reapply_at,
        }))
        .expect("vanity info")
    }

    #[test]
    fn applying_waits_for_the_review_and_the_reapply_date() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-28T12:00:00Z")
            .expect("now")
            .to_utc();
        assert!(!vanity_info("pending", None).can_apply(now));
        assert!(!vanity_info("rejected", Some("2026-12-28T00:00:00.000Z")).can_apply(now));
        assert!(vanity_info("rejected", Some("2026-11-27T00:00:00.000Z")).can_apply(now));
        let empty: SpaceVanityInfo = serde_json::from_value(serde_json::json!({
            "uses": 0,
            "application": null,
            "canReapplyAt": null,
        }))
        .expect("empty");
        assert!(empty.can_apply(now));
    }

    #[test]
    fn staff_applications_carry_the_space_and_page_cursor() {
        let page: StaffApplicationsPage = serde_json::from_value(serde_json::json!({
            "applications": [{
                "id": "9",
                "spaceId": "2",
                "userId": "3",
                "pitch": "A space about rust",
                "status": "pending",
                "createdAt": "2026-11-28T00:00:00.000Z",
                "space": { "id": "2", "name": "Rust", "icon": null, "flags": "1", "memberCount": 4 },
                "user": { "id": "3", "username": "bob" },
                "reviewedBy": null,
            }],
            "hasMore": true,
        }))
        .expect("page");
        assert_eq!(page.next_before().as_deref(), Some("9"));
        assert_eq!(page.applications[0].space.flag_bits(), 1);
    }
}
