use mutualzz_protocol::{ApiTheme, BitfieldValue, SPACE_FLAG_NSFW_LOCKED, User};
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
    #[serde(default)]
    pub attachments: Vec<ReportedAttachment>,
    #[serde(default)]
    pub embeds: Vec<ReportedEmbed>,
    #[serde(default)]
    pub nsfw: bool,
    #[serde(default)]
    pub nsfw_detected: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedAttachment {
    pub id: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub nsfw_status: Option<String>,
}

impl ReportedAttachment {
    pub fn is_removable(&self) -> bool {
        self.nsfw_status.as_deref() != Some("removed")
            && self.url.as_deref().is_some_and(|url| !url.is_empty())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedEmbed {
    #[serde(rename = "type", default)]
    pub embed_type: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

impl ReportedEmbed {
    pub fn is_removable(&self) -> bool {
        self.embed_type.as_deref() != Some("post")
    }

    pub fn label(&self) -> String {
        self.title
            .clone()
            .filter(|title| !title.is_empty())
            .or_else(|| self.url.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedMessageContent {
    #[serde(default)]
    pub context: Vec<ReportedMessage>,
    #[serde(default)]
    pub reported: Option<ReportedMessage>,
    #[serde(default)]
    pub is_direct_message: bool,
    #[serde(default)]
    pub channel_nsfw: bool,
    #[serde(default)]
    pub channel_nsfw_locked: bool,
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
    #[serde(default)]
    pub nsfw: bool,
    #[serde(default)]
    pub flags: Option<BitfieldValue>,
}

impl ReportedSpace {
    pub fn nsfw_locked(&self) -> bool {
        self.flags
            .as_ref()
            .is_some_and(|flags| flags.bits() & SPACE_FLAG_NSFW_LOCKED != 0)
    }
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
    #[serde(default)]
    pub spec: mutualzz_protocol::CosmeticSpec,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportNsfwTarget {
    Post,
    Space,
    Channel,
}

impl ReportNsfwTarget {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Post => "staff:report.safety.targetPost",
            Self::Space => "staff:report.safety.targetSpace",
            Self::Channel => "staff:report.safety.targetChannel",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportNsfwState {
    pub target: ReportNsfwTarget,
    pub nsfw: bool,
    pub locked: bool,
}

impl ReportNsfwState {
    pub fn status_key(&self) -> &'static str {
        match (self.nsfw, self.locked) {
            (false, _) => "staff:report.safety.notMarked",
            (true, true) => "staff:report.safety.markedLocked",
            (true, false) => "staff:report.safety.marked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportMediaRemoval {
    Attachment(String),
    Embed { index: usize, url: String },
}

impl ReportMediaRemoval {
    pub fn body(&self) -> serde_json::Value {
        match self {
            Self::Attachment(attachment_id) => serde_json::json!({ "attachmentId": attachment_id }),
            Self::Embed { index, url } => {
                serde_json::json!({ "embedIndex": index, "embedUrl": url })
            }
        }
    }
}

impl ReportContent {
    pub fn nsfw_state(&self) -> Option<ReportNsfwState> {
        match self {
            Self::Post { data } => Some(ReportNsfwState {
                target: ReportNsfwTarget::Post,
                nsfw: data.post.nsfw,
                locked: data.post.nsfw_detected,
            }),
            Self::Space { data } => Some(ReportNsfwState {
                target: ReportNsfwTarget::Space,
                nsfw: data.space.nsfw,
                locked: data.space.nsfw_locked(),
            }),
            Self::Message { data } if !data.is_direct_message => Some(ReportNsfwState {
                target: ReportNsfwTarget::Channel,
                nsfw: data.channel_nsfw,
                locked: data.channel_nsfw_locked,
            }),
            _ => None,
        }
    }

    pub fn reported_media(&self) -> Option<&ReportedMessage> {
        match self {
            Self::Message { data } => data.reported.as_ref(),
            Self::Post { data } => Some(&data.post),
            _ => None,
        }
    }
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
        "child_safety" => Some("common:report.reasons.child_safety"),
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
    fn safety_state_follows_the_content() {
        let mut detail = report_json();
        detail["content"] = serde_json::json!({
            "type": "message",
            "data": {
                "context": [],
                "reported": {
                    "id": "20",
                    "createdAt": "2025-01-01T00:00:00.000Z",
                    "attachments": [
                        { "id": "1", "filename": "a.png", "contentType": "image/png", "url": "https://cdn/a.png" },
                        { "id": "2", "filename": "b.png", "contentType": "image/png", "url": "https://cdn/b.png", "nsfwStatus": "removed" }
                    ],
                    "embeds": [{ "type": "link", "url": "https://example.com" }, { "type": "post" }]
                },
                "isDirectMessage": false,
                "channelNsfw": true,
                "channelNsfwLocked": true,
            },
        });
        let parsed: ReportDetail = serde_json::from_value(detail.clone()).expect("message");
        let state = parsed.content.nsfw_state().expect("state");
        assert_eq!(state.target, ReportNsfwTarget::Channel);
        assert_eq!(state.status_key(), "staff:report.safety.markedLocked");
        let media = parsed.content.reported_media().expect("media");
        assert_eq!(
            media
                .attachments
                .iter()
                .filter(|attachment| attachment.is_removable())
                .count(),
            1
        );
        assert_eq!(
            media
                .embeds
                .iter()
                .filter(|embed| embed.is_removable())
                .count(),
            1
        );

        detail["content"]["data"]["isDirectMessage"] = true.into();
        let parsed: ReportDetail = serde_json::from_value(detail.clone()).expect("dm");
        assert!(parsed.content.nsfw_state().is_none());

        detail["content"] = serde_json::json!({
            "type": "space",
            "data": { "space": { "id": "5", "name": "Space", "nsfw": true, "flags": "256" } },
        });
        let parsed: ReportDetail = serde_json::from_value(detail).expect("space");
        let state = parsed.content.nsfw_state().expect("space state");
        assert!(state.nsfw && state.locked);
        assert_eq!(
            ReportMediaRemoval::Embed {
                index: 0,
                url: "u".into()
            }
            .body(),
            serde_json::json!({ "embedIndex": 0, "embedUrl": "u" })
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
