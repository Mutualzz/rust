use serde::{Deserialize, Serialize};

use super::StaffPerson;

pub const ANY_SUPPORT_FILTER: &str = "any";
pub const DEFAULT_SUPPORT_STATUS: &str = "open";
pub const SUPPORT_STATUSES: [&str; 4] = ["open", "awaiting_reply", "resolved", "closed"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportTicket {
    pub id: String,
    pub category: String,
    pub subject: String,
    pub status: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub last_message_at: String,
    #[serde(default)]
    pub created_at: String,
    pub user: StaffPerson,
    #[serde(default)]
    pub assigned_to: Option<StaffPerson>,
}

impl SupportTicket {
    pub fn is_pending(&self) -> bool {
        self.status == "open" || self.status == "awaiting_reply"
    }

    pub fn platform_text(&self) -> Option<String> {
        let platform = self
            .platform
            .clone()
            .filter(|platform| !platform.is_empty());
        let version = self
            .app_version
            .as_deref()
            .filter(|version| !version.is_empty())
            .map(|version| format!("v{version}"));
        let parts: Vec<String> = platform.into_iter().chain(version).collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    pub fn is_assigned_to(&self, user_id: &str) -> bool {
        self.assigned_to
            .as_ref()
            .is_some_and(|assignee| assignee.id == user_id)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportMessage {
    pub id: String,
    pub body: String,
    #[serde(default)]
    pub is_staff: bool,
    pub created_at: String,
    pub author: StaffPerson,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportTicketDetail {
    #[serde(flatten)]
    pub ticket: SupportTicket,
    #[serde(default)]
    pub messages: Vec<SupportMessage>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaffTicketFilter {
    pub status: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum StaffTicketUpdate {
    #[serde(rename = "status")]
    Status(String),
    #[serde(rename = "assignedToId")]
    Assignee(Option<String>),
}

pub fn support_filter(value: &str) -> Option<String> {
    (value != ANY_SUPPORT_FILTER).then(|| value.to_owned())
}

pub fn support_status_key(status: &str) -> String {
    format!("staff:support.status.{status}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(status: &str, platform: Option<&str>, version: Option<&str>) -> SupportTicket {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "category": "bug",
            "subject": "Crash",
            "status": status,
            "platform": platform,
            "appVersion": version,
            "lastMessageAt": "2025-01-01T00:00:00.000Z",
            "createdAt": "2025-01-01T00:00:00.000Z",
            "user": { "id": "2", "username": "bob" },
            "assignedTo": { "id": "7", "username": "mod", "avatar": null },
        }))
        .expect("ticket")
    }

    #[test]
    fn platform_text_joins_what_is_present() {
        assert_eq!(
            ticket("open", Some("windows"), Some("6.1.0")).platform_text(),
            Some("windows v6.1.0".to_owned())
        );
        assert_eq!(
            ticket("open", None, Some("6.1.0")).platform_text(),
            Some("v6.1.0".to_owned())
        );
        assert_eq!(ticket("open", Some(""), None).platform_text(), None);
    }

    #[test]
    fn only_open_and_awaiting_tickets_are_pending() {
        assert!(ticket("open", None, None).is_pending());
        assert!(ticket("awaiting_reply", None, None).is_pending());
        assert!(!ticket("resolved", None, None).is_pending());
        assert!(!ticket("closed", None, None).is_pending());
    }

    #[test]
    fn assignee_is_matched_by_id() {
        assert!(ticket("open", None, None).is_assigned_to("7"));
        assert!(!ticket("open", None, None).is_assigned_to("2"));
    }

    #[test]
    fn updates_serialize_to_one_field() {
        let json = |update: StaffTicketUpdate| serde_json::to_value(update).expect("update");
        assert_eq!(
            json(StaffTicketUpdate::Status("resolved".to_owned())),
            serde_json::json!({ "status": "resolved" })
        );
        assert_eq!(
            json(StaffTicketUpdate::Assignee(None)),
            serde_json::json!({ "assignedToId": null })
        );
        assert_eq!(
            json(StaffTicketUpdate::Assignee(Some("7".to_owned()))),
            serde_json::json!({ "assignedToId": "7" })
        );
    }

    #[test]
    fn detail_decodes_messages() {
        let detail: SupportTicketDetail = serde_json::from_value(serde_json::json!({
            "id": "1",
            "category": "bug",
            "subject": "Crash",
            "status": "open",
            "user": { "id": "2", "username": "bob" },
            "messages": [{
                "id": "3",
                "body": "help",
                "isStaff": false,
                "createdAt": "2025-01-01T00:00:00.000Z",
                "author": { "id": "2", "username": "bob", "avatar": "hash" },
            }],
        }))
        .expect("detail");
        assert_eq!(detail.messages[0].author.avatar.as_deref(), Some("hash"));
        assert_eq!(support_filter(ANY_SUPPORT_FILTER), None);
    }
}
