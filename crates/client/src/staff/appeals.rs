use serde::Deserialize;

use super::StaffPerson;

pub const ANY_APPEAL_STATUS: &str = "any";
pub const DEFAULT_APPEAL_STATUS: &str = "pending";
pub const APPEAL_STATUSES: [&str; 3] = ["pending", "accepted", "rejected"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppealSpace {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appeal {
    pub id: String,
    pub message: String,
    pub status: String,
    #[serde(default)]
    pub staff_response: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub user: StaffPerson,
    #[serde(default)]
    pub space: Option<AppealSpace>,
    #[serde(default)]
    pub reviewed_by: Option<StaffPerson>,
}

impl Appeal {
    pub fn is_pending(&self) -> bool {
        self.status == "pending"
    }
}

pub fn appeal_status_filter(status: &str) -> Option<String> {
    (status != ANY_APPEAL_STATUS).then(|| status.to_owned())
}

pub fn appeal_status_key(status: &str) -> String {
    format!("staff:appeals.status.{status}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appeal_decodes_with_and_without_a_space() {
        let appeal: Appeal = serde_json::from_value(serde_json::json!({
            "id": "1",
            "message": "please",
            "status": "pending",
            "createdAt": "2025-01-01T00:00:00.000Z",
            "user": { "id": "2", "username": "bob" },
            "space": { "id": "3", "name": "Space", "icon": null },
            "reviewedBy": null,
        }))
        .expect("appeal");
        assert!(appeal.is_pending());
        assert_eq!(
            appeal.space.map(|space| space.name).as_deref(),
            Some("Space")
        );
        assert_eq!(appeal_status_filter(ANY_APPEAL_STATUS), None);
        assert_eq!(
            appeal_status_filter("accepted").as_deref(),
            Some("accepted")
        );
    }
}
