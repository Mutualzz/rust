use mutualzz_protocol::{ApiTheme, User};
use serde::Deserialize;

use super::StaffPerson;
use crate::fonts::library::ApiFont;

pub const ANY_REPORT_FILTER: &str = "any";
pub const DEFAULT_REPORT_STATUS: &str = "pending";
pub const REPORT_STATUSES: [&str; 4] = ["pending", "reviewed", "dismissed", "actioned"];
pub const REPORT_TARGET_TYPES: [&str; 8] = [
    "message", "post", "comment", "user", "space", "theme", "font", "cosmetic",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub reason: String,
    #[serde(default)]
    pub description: Option<String>,
    pub status: String,
    pub created_at: String,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub reporter: StaffPerson,
    #[serde(default)]
    pub reviewed_by: Option<StaffPerson>,
}

impl Report {
    pub fn is_pending(&self) -> bool {
        self.status == "pending"
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportsPage {
    pub reports: Vec<Report>,
    pub has_more: bool,
}

impl ReportsPage {
    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| self.reports.last().map(|report| report.id.clone()))
            .flatten()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDetail {
    #[serde(flatten)]
    pub report: Report,
    pub content: ReportContent,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedMessage {
    pub id: String,
    #[serde(default)]
    pub content: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub author: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedMessageContent {
    #[serde(default)]
    pub context: Vec<ReportedMessage>,
    #[serde(default)]
    pub is_direct_message: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedPostContent {
    pub post: ReportedMessage,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedCommentContent {
    pub comment: ReportedMessage,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedUserContent {
    pub user: User,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedSpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub member_count: i64,
    #[serde(default)]
    pub owner: Option<StaffPerson>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedSpaceContent {
    pub space: ReportedSpace,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedThemeContent {
    pub theme: ApiTheme,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedFontContent {
    pub font: ApiFont,
    #[serde(default)]
    pub owner: Option<StaffPerson>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedCosmetic {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedCosmeticContent {
    pub cosmetic: ReportedCosmetic,
    #[serde(default)]
    pub author: Option<StaffPerson>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ReportContent {
    Message {
        data: ReportedMessageContent,
    },
    Post {
        data: ReportedPostContent,
    },
    Comment {
        data: ReportedCommentContent,
    },
    User {
        data: ReportedUserContent,
    },
    Space {
        data: ReportedSpaceContent,
    },
    Theme {
        data: Box<ReportedThemeContent>,
    },
    Font {
        data: ReportedFontContent,
    },
    Cosmetic {
        data: ReportedCosmeticContent,
    },
    Unavailable {
        message: String,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakedownOutcome {
    #[serde(default)]
    pub content_removed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReportFilters {
    pub status: Option<String>,
    pub target_type: Option<String>,
}

impl ReportFilters {
    pub fn new(status: &str, target_type: &str) -> Self {
        let effective = |value: &str| (value != ANY_REPORT_FILTER).then(|| value.to_owned());
        Self {
            status: effective(status),
            target_type: effective(target_type),
        }
    }
}

pub fn report_reason_key(reason: &str) -> Option<&'static str> {
    match reason {
        "spam" => Some("common:report.reasons.spam"),
        "harassment" => Some("common:report.reasons.harassment"),
        "hate_speech" => Some("common:report.reasons.hate_speech"),
        "nsfw" => Some("common:report.reasons.nsfw"),
        "self_harm" => Some("common:report.reasons.self_harm"),
        "impersonation" => Some("common:report.reasons.impersonation"),
        "misinformation" => Some("common:report.reasons.misinformation"),
        "copyright" => Some("common:report.reasons.copyright"),
        "other" => Some("common:report.reasons.other"),
        _ => None,
    }
}

pub fn report_status_key(status: &str) -> String {
    format!("staff:report.status.{status}")
}

pub fn report_target_type_key(target_type: &str) -> String {
    format!("staff:report.targetTypes.{target_type}")
}

pub fn report_takedown_key(target_type: &str) -> &'static str {
    if target_type == "space" {
        "staff:report.actions.shutDownSpace"
    } else {
        "staff:report.actions.takeDownContent"
    }
}

pub fn report_lockdown_key(target_type: &str) -> Option<&'static str> {
    (target_type == "space").then_some("staff:report.actions.lockDownSpace")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_json() -> serde_json::Value {
        serde_json::json!({
            "id": "10",
            "targetType": "message",
            "targetId": "20",
            "reason": "spam",
            "status": "pending",
            "createdAt": "2025-01-01T00:00:00.000Z",
            "reporter": { "id": "1", "username": "bob" },
            "reviewedBy": null,
        })
    }

    #[test]
    fn report_decodes_without_a_reviewer() {
        let report: Report = serde_json::from_value(report_json()).expect("report");
        assert!(report.is_pending());
        assert!(report.reviewed_by.is_none());
    }

    #[test]
    fn report_detail_decodes_each_content_type() {
        let mut detail = report_json();
        detail["content"] = serde_json::json!({
            "type": "message",
            "data": {
                "context": [{ "id": "20", "content": "hi", "createdAt": "2025-01-01T00:00:00.000Z", "author": null }],
                "isDirectMessage": true,
                "channelType": 1,
            },
        });
        let parsed: ReportDetail = serde_json::from_value(detail.clone()).expect("message");
        assert!(matches!(
            parsed.content,
            ReportContent::Message { ref data } if data.is_direct_message && data.context.len() == 1
        ));

        detail["content"] = serde_json::json!({ "type": "unavailable", "message": "gone" });
        let parsed: ReportDetail = serde_json::from_value(detail.clone()).expect("unavailable");
        assert!(
            matches!(parsed.content, ReportContent::Unavailable { ref message } if message == "gone")
        );

        detail["content"] = serde_json::json!({
            "type": "space",
            "data": { "space": { "id": "5", "name": "Space", "memberCount": 3, "owner": { "id": "1", "username": "owner" } } },
        });
        let parsed: ReportDetail = serde_json::from_value(detail).expect("space");
        assert!(
            matches!(parsed.content, ReportContent::Space { ref data } if data.space.member_count == 3)
        );
    }

    #[test]
    fn filters_drop_any() {
        let filters = ReportFilters::new("pending", ANY_REPORT_FILTER);
        assert_eq!(filters.status.as_deref(), Some("pending"));
        assert_eq!(filters.target_type, None);
    }

    #[test]
    fn labels_follow_the_target_type() {
        assert_eq!(
            report_takedown_key("space"),
            "staff:report.actions.shutDownSpace"
        );
        assert_eq!(
            report_takedown_key("post"),
            "staff:report.actions.takeDownContent"
        );
        assert_eq!(report_lockdown_key("post"), None);
        assert_eq!(
            report_reason_key("hate_speech"),
            Some("common:report.reasons.hate_speech")
        );
        assert_eq!(report_reason_key("new_reason"), None);
    }
}
