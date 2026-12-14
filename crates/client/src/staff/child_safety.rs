use serde::Deserialize;

pub const ANY_CHILD_SAFETY_STATUS: &str = "any";
pub const CHILD_SAFETY_STATUSES: [&str; 3] = ["pending", "submitted", "failed"];
pub const CHILD_SAFETY_PAGE_LIMIT: usize = 50;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSafetyUser {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    pub created_at: String,
}

impl ChildSafetyUser {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSafetyIncident {
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub user: Option<ChildSafetyUser>,
    pub ip_address: String,
    pub uploaded_at: String,
    pub filename: String,
    pub mime_type: String,
    pub sha256: String,
    pub route: String,
    #[serde(default)]
    pub space_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub post_id: Option<String>,
    #[serde(default)]
    pub is_test: bool,
    #[serde(default)]
    pub quarantined: bool,
    #[serde(default)]
    pub ncmec_report_id: Option<String>,
    pub ncmec_status: String,
    #[serde(default)]
    pub ncmec_attempts: u32,
    #[serde(default)]
    pub ncmec_submitted_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub legal_hold: bool,
    #[serde(default)]
    pub legal_hold_reason: Option<String>,
    #[serde(default)]
    pub purged_at: Option<String>,
}

impl ChildSafetyIncident {
    pub fn uploader_name(&self) -> &str {
        self.user
            .as_ref()
            .map_or(&self.user_id, |user| user.display_name())
    }

    pub fn can_retry(&self) -> bool {
        self.ncmec_status == "failed" && self.quarantined
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSafetySpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub locked_down: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChildSafetyInviteCreator {
    pub user: ChildSafetyUser,
    pub invites: u64,
    pub uses: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChildSafetyRecentUploader {
    pub user: ChildSafetyUser,
    pub messages: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChildSafetyMemberIncidents {
    pub user: ChildSafetyUser,
    pub incidents: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSafetySpaceReview {
    #[serde(default)]
    pub space: Option<ChildSafetySpace>,
    #[serde(default)]
    pub owner: Option<ChildSafetyUser>,
    #[serde(default)]
    pub moderators: Vec<ChildSafetyUser>,
    #[serde(default)]
    pub invite_creators: Vec<ChildSafetyInviteCreator>,
    #[serde(default)]
    pub recent_uploaders: Vec<ChildSafetyRecentUploader>,
    #[serde(default)]
    pub members_with_incidents: Vec<ChildSafetyMemberIncidents>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSafetyIncidentDetail {
    pub incident: ChildSafetyIncident,
    #[serde(default)]
    pub other_incidents_from_user: Vec<ChildSafetyIncident>,
    #[serde(default)]
    pub same_ip_incidents: Vec<ChildSafetyIncident>,
    #[serde(default)]
    pub space_review: Option<ChildSafetySpaceReview>,
}

pub fn child_safety_status_key(status: &str) -> String {
    format!("staff:childSafety.status.{status}")
}

pub fn child_safety_status_filter(status: &str) -> Option<String> {
    (status != ANY_CHILD_SAFETY_STATUS).then(|| status.to_owned())
}

pub fn next_child_safety_before(page: &[ChildSafetyIncident]) -> Option<String> {
    (page.len() == CHILD_SAFETY_PAGE_LIMIT)
        .then(|| page.last().map(|incident| incident.id.clone()))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn incident(id: &str, status: &str, quarantined: bool) -> ChildSafetyIncident {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "userId": "7",
            "user": null,
            "ipAddress": "203.0.113.5",
            "uploadedAt": "2026-12-11T10:00:00.000Z",
            "filename": "image.png",
            "mimeType": "image/png",
            "sha256": "abc",
            "route": "/channels/1/messages",
            "spaceId": null,
            "channelId": "1",
            "postId": null,
            "detector": "arachnid",
            "isTest": true,
            "quarantined": quarantined,
            "ncmecReportId": null,
            "ncmecStatus": status,
            "ncmecAttempts": 8,
            "ncmecSubmittedAt": null,
            "lastError": "timeout",
            "legalHold": false,
            "legalHoldReason": null,
            "purgedAt": null,
            "createdAt": "2026-12-11T10:00:00.000Z",
        }))
        .expect("incident")
    }

    #[test]
    fn incidents_decode_with_null_fields() {
        let decoded = incident("42", "failed", true);
        assert_eq!(decoded.uploader_name(), "7");
        assert_eq!(decoded.ncmec_attempts, 8);
        assert!(decoded.space_id.is_none());
    }

    #[test]
    fn retry_needs_a_failed_quarantined_incident() {
        assert!(incident("1", "failed", true).can_retry());
        assert!(!incident("1", "failed", false).can_retry());
        assert!(!incident("1", "pending", true).can_retry());
    }

    #[test]
    fn any_status_sends_no_filter() {
        assert_eq!(child_safety_status_filter(ANY_CHILD_SAFETY_STATUS), None);
        assert_eq!(
            child_safety_status_filter("failed"),
            Some("failed".to_owned())
        );
    }

    #[test]
    fn next_page_needs_a_full_page() {
        let full: Vec<ChildSafetyIncident> = (0..CHILD_SAFETY_PAGE_LIMIT)
            .map(|index| incident(&index.to_string(), "pending", true))
            .collect();
        assert_eq!(next_child_safety_before(&full), Some("49".to_owned()));
        assert_eq!(next_child_safety_before(&full[..2]), None);
    }
}
