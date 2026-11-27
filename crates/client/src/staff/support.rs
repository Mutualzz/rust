use serde::Deserialize;

use super::StaffPerson;

pub const ANY_SUPPORT_STATUS: &str = "any";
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
    pub user: StaffPerson,
}

impl SupportTicket {
    pub fn accepts_replies(&self) -> bool {
        self.status != "closed" && self.status != "resolved"
    }

    pub fn client_line(&self) -> String {
        let mut line = format!("@{}", self.user.username);
        if let Some(platform) = self.platform.as_deref().filter(|value| !value.is_empty()) {
            line.push_str(" · ");
            line.push_str(platform);
        }
        if let Some(version) = self
            .app_version
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            line.push_str(" v");
            line.push_str(version);
        }
        line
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

pub fn support_status_filter(status: &str) -> Option<String> {
    (status != ANY_SUPPORT_STATUS).then(|| status.to_owned())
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
        }))
        .expect("ticket")
    }

    #[test]
    fn client_line_adds_platform_and_version_when_present() {
        assert_eq!(
            ticket("open", Some("windows"), Some("6.1.0")).client_line(),
            "@bob · windows v6.1.0"
        );
        assert_eq!(ticket("open", None, None).client_line(), "@bob");
    }

    #[test]
    fn replies_stop_once_a_ticket_is_resolved_or_closed() {
        assert!(ticket("open", None, None).accepts_replies());
        assert!(ticket("awaiting_reply", None, None).accepts_replies());
        assert!(!ticket("resolved", None, None).accepts_replies());
        assert!(!ticket("closed", None, None).accepts_replies());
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
                "author": { "id": "2", "username": "bob" },
            }],
        }))
        .expect("detail");
        assert_eq!(detail.messages.len(), 1);
        assert_eq!(support_status_filter(ANY_SUPPORT_STATUS), None);
    }
}
