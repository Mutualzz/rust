use mutualzz_protocol::Space;
use serde::Deserialize;

use super::StaffPerson;
use crate::discovery::SpaceDiscoveryRequirement;

pub const DISCOVERY_STATUSES: [&str; 5] =
    ["pending", "approved", "rejected", "delisted", "withdrawn"];
pub const DEFAULT_DISCOVERY_STATUS: &str = "pending";
pub const DISCOVERY_REASON_MAX_LENGTH: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffDiscoverySpace {
    #[serde(flatten)]
    pub space: Space,
    #[serde(default)]
    pub member_count: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffDiscoveryApplication {
    pub id: String,
    pub space_id: String,
    pub pitch: String,
    pub status: String,
    #[serde(default)]
    pub staff_response: Option<String>,
    pub created_at: String,
    pub space: StaffDiscoverySpace,
    pub user: StaffPerson,
    #[serde(default)]
    pub reviewed_by: Option<StaffPerson>,
    #[serde(default)]
    pub requirements: Vec<SpaceDiscoveryRequirement>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffDiscoveryPage {
    #[serde(default)]
    pub applications: Vec<StaffDiscoveryApplication>,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryDecision {
    Approve,
    Reject,
    Delist,
}

impl DiscoveryDecision {
    pub fn path(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Reject => "reject",
            Self::Delist => "delist",
        }
    }
}

impl StaffDiscoveryApplication {
    pub fn is_pending(&self) -> bool {
        self.status == "pending"
    }

    pub fn is_approved(&self) -> bool {
        self.status == "approved"
    }
}

pub fn discovery_status_key(status: &str) -> String {
    format!("staff:discovery.status.{status}")
}

pub fn next_discovery_before(page: &StaffDiscoveryPage) -> Option<String> {
    page.has_more
        .then(|| {
            page.applications
                .last()
                .map(|application| application.id.clone())
        })
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_decodes_and_pages_by_the_last_id() {
        let page: StaffDiscoveryPage = serde_json::from_value(serde_json::json!({
            "applications": [{
                "id": "9",
                "spaceId": "2",
                "userId": "3",
                "pitch": "Come hang out",
                "status": "pending",
                "staffResponse": null,
                "createdAt": "2026-12-13T00:00:00.000Z",
                "space": {
                    "id": "2",
                    "name": "Space",
                    "icon": null,
                    "flags": "0",
                    "memberCount": 14,
                    "createdAt": "2026-12-01T00:00:00.000Z",
                    "ownerId": "3",
                },
                "user": { "id": "3", "username": "owner" },
                "reviewedBy": null,
                "requirements": [{ "key": "icon", "met": true }],
            }],
            "hasMore": true,
        }))
        .expect("page");
        let application = &page.applications[0];
        assert!(application.is_pending());
        assert_eq!(application.space.member_count, 14);
        assert_eq!(next_discovery_before(&page).as_deref(), Some("9"));
        assert_eq!(DiscoveryDecision::Delist.path(), "delist");
    }
}
