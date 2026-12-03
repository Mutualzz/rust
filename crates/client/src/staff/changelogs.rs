use mutualzz_i18n::t_args;

use super::{DATE_TIME_FORMAT, format_staff_date};
use crate::Changelog;

pub const CHANGELOG_PAGE_LIMIT: usize = 25;
pub const PREVIEW_CHANGELOG_ID: &str = "changelog-preview";
const PREVIEW_TITLE: &str = "What’s new in this release";
const PREVIEW_BODY: &str =
    "## Highlights\n- Something shiny\n- Something fixed\n\nThanks for updating!";
const PREVIEW_DESKTOP_VERSION: &str = "6.26.0";
const PREVIEW_DESKTOP_RUST_VERSION: &str = "7.0.0";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangelogDraft {
    pub title: String,
    pub body: String,
    pub image_url: String,
    pub desktop_version: String,
    pub desktop_rust_version: String,
    pub mobile_version: String,
}

fn trimmed(value: &str) -> Option<String> {
    Some(value.trim().to_owned()).filter(|value| !value.is_empty())
}

impl ChangelogDraft {
    pub fn has_version(&self) -> bool {
        trimmed(&self.desktop_version).is_some()
            || trimmed(&self.desktop_rust_version).is_some()
            || trimmed(&self.mobile_version).is_some()
    }

    pub fn can_publish(&self) -> bool {
        trimmed(&self.title).is_some() && trimmed(&self.body).is_some() && self.has_version()
    }

    pub fn publish_body(&self) -> serde_json::Value {
        serde_json::json!({
            "title": self.title.trim(),
            "body": self.body.trim(),
            "imageUrl": trimmed(&self.image_url),
            "desktopVersion": trimmed(&self.desktop_version),
            "desktopRustVersion": trimmed(&self.desktop_rust_version),
            "mobileVersion": trimmed(&self.mobile_version),
        })
    }

    pub fn preview(&self, now_iso: String) -> Changelog {
        Changelog {
            id: PREVIEW_CHANGELOG_ID.to_owned(),
            title: trimmed(&self.title).unwrap_or_else(|| PREVIEW_TITLE.to_owned()),
            body: trimmed(&self.body).unwrap_or_else(|| PREVIEW_BODY.to_owned()),
            image_url: trimmed(&self.image_url),
            desktop_version: Some(
                trimmed(&self.desktop_version)
                    .unwrap_or_else(|| PREVIEW_DESKTOP_VERSION.to_owned()),
            ),
            desktop_rust_version: Some(
                trimmed(&self.desktop_rust_version)
                    .unwrap_or_else(|| PREVIEW_DESKTOP_RUST_VERSION.to_owned()),
            ),
            mobile_version: trimmed(&self.mobile_version),
            published_at: now_iso,
        }
    }
}

pub fn changelog_meta_line(changelog: &Changelog) -> String {
    let mut line = format_staff_date(&changelog.published_at, DATE_TIME_FORMAT);
    if let Some(version) = changelog
        .desktop_version
        .as_deref()
        .filter(|version| !version.is_empty())
    {
        line.push_str(" · ");
        line.push_str(&t_args(
            "staff:changelogs.desktop",
            &[("version", &version)],
        ));
    }
    if let Some(version) = changelog
        .desktop_rust_version
        .as_deref()
        .filter(|version| !version.is_empty())
    {
        line.push_str(" · ");
        line.push_str(&t_args(
            "staff:changelogs.desktopRust",
            &[("version", &version)],
        ));
    }
    if let Some(version) = changelog
        .mobile_version
        .as_deref()
        .filter(|version| !version.is_empty())
    {
        line.push_str(" · ");
        line.push_str(&t_args("staff:changelogs.mobile", &[("version", &version)]));
    }
    line
}

pub fn next_changelog_page_before(page: &[Changelog]) -> Option<String> {
    (page.len() == CHANGELOG_PAGE_LIMIT)
        .then(|| page.last().map(|changelog| changelog.id.clone()))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_needs_a_title_a_body_and_a_version() {
        let mut draft = ChangelogDraft {
            title: "Title".to_owned(),
            body: "Body".to_owned(),
            ..ChangelogDraft::default()
        };
        assert!(!draft.can_publish());
        draft.desktop_rust_version = "7.0.0-beta.1".to_owned();
        assert!(draft.can_publish());
        draft.desktop_rust_version.clear();
        draft.mobile_version = " 3.0.0 ".to_owned();
        assert!(draft.can_publish());
        draft.title = "   ".to_owned();
        assert!(!draft.can_publish());
    }

    #[test]
    fn publish_body_sends_null_for_empty_optional_fields() {
        let draft = ChangelogDraft {
            title: " Title ".to_owned(),
            body: "Body".to_owned(),
            desktop_version: "6.0.0".to_owned(),
            ..ChangelogDraft::default()
        };
        let body = draft.publish_body();
        assert_eq!(body["title"], "Title");
        assert_eq!(body["desktopVersion"], "6.0.0");
        assert!(body["imageUrl"].is_null());
        assert!(body["mobileVersion"].is_null());
        assert!(body["desktopRustVersion"].is_null());
    }

    #[test]
    fn preview_fills_in_placeholder_content() {
        let preview = ChangelogDraft::default().preview("2025-01-01T00:00:00Z".to_owned());
        assert_eq!(preview.id, PREVIEW_CHANGELOG_ID);
        assert_eq!(preview.title, PREVIEW_TITLE);
        assert_eq!(
            preview.desktop_version.as_deref(),
            Some(PREVIEW_DESKTOP_VERSION)
        );
        assert_eq!(
            preview.desktop_rust_version.as_deref(),
            Some(PREVIEW_DESKTOP_RUST_VERSION)
        );
        assert_eq!(preview.mobile_version, None);
        assert_eq!(preview.image_url, None);
    }
}
