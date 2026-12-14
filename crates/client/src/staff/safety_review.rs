use serde::Deserialize;

pub const SAFETY_REVIEW_PAGE_LIMIT: usize = 50;
pub const SAFETY_REVIEW_QUEUES: [&str; 5] = ["review", "failed", "removed", "cleared", "confirmed"];
pub const DEFAULT_SAFETY_REVIEW_QUEUE: &str = "review";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyReviewUser {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyReviewItem {
    pub id: String,
    pub target_type: String,
    pub uploader_id: String,
    #[serde(default)]
    pub uploader: Option<SafetyReviewUser>,
    pub content_type: String,
    #[serde(default)]
    pub filename: Option<String>,
    pub status: String,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub high_score: Option<f64>,
    #[serde(default)]
    pub nsfw_score: Option<f64>,
    #[serde(default)]
    pub has_file: bool,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyReviewDecision {
    Clear,
    Confirm,
}

impl SafetyReviewDecision {
    pub fn path(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Confirm => "confirm",
        }
    }
}

impl SafetyReviewItem {
    pub fn uploader_name(&self) -> &str {
        self.uploader
            .as_ref()
            .and_then(|uploader| {
                uploader
                    .global_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .or(Some(uploader.username.as_str()))
            })
            .unwrap_or(&self.uploader_id)
    }

    pub fn can_clear(&self) -> bool {
        matches!(
            self.status.as_str(),
            "review" | "removed" | "failed" | "confirmed"
        )
    }

    pub fn can_confirm(&self) -> bool {
        matches!(self.status.as_str(), "review" | "failed")
    }

    pub fn can_keep_removed(&self) -> bool {
        self.status == "removed"
    }

    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image/")
    }
}

pub fn next_safety_review_before(page: &[SafetyReviewItem]) -> Option<String> {
    (page.len() == SAFETY_REVIEW_PAGE_LIMIT)
        .then(|| page.last().map(|item| item.id.clone()))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(status: &str) -> SafetyReviewItem {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "targetType": "message_attachment",
            "targetId": "2",
            "itemId": "3",
            "uploaderId": "4",
            "uploader": { "id": "4", "username": "azrael", "globalName": null },
            "contentType": "image/png",
            "filename": "cat.png",
            "status": status,
            "action": null,
            "highScore": 0.5,
            "nsfwScore": 0.4,
            "hasFile": true,
            "lastError": null,
            "reviewedById": null,
            "reviewedAt": null,
            "createdAt": "2026-12-12T10:00:00.000Z"
        }))
        .expect("item")
    }

    #[test]
    fn decisions_follow_the_status() {
        let review = item("review");
        assert!(review.can_clear() && review.can_confirm() && !review.can_keep_removed());
        let removed = item("removed");
        assert!(removed.can_clear() && !removed.can_confirm() && removed.can_keep_removed());
        let cleared = item("cleared");
        assert!(!cleared.can_clear() && !cleared.can_confirm() && !cleared.can_keep_removed());
        assert_eq!(review.uploader_name(), "azrael");
    }

    #[test]
    fn only_full_pages_have_a_next_page() {
        let page: Vec<SafetyReviewItem> = (0..SAFETY_REVIEW_PAGE_LIMIT)
            .map(|_index| item("review"))
            .collect();
        assert_eq!(next_safety_review_before(&page), Some("1".to_owned()));
        assert_eq!(next_safety_review_before(&page[..3]), None);
    }
}
