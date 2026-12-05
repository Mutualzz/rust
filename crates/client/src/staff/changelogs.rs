use std::path::PathBuf;

use mutualzz_i18n::t;

use crate::Changelog;

pub const CHANGELOG_PAGE_LIMIT: usize = 25;
pub const PREVIEW_CHANGELOG_ID: &str = "changelog-preview";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangelogDraft {
    pub title: String,
    pub body: String,
    pub image_path: Option<PathBuf>,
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

    pub fn publish_fields(&self) -> Vec<(&'static str, String)> {
        [
            ("title", trimmed(&self.title)),
            ("body", trimmed(&self.body)),
            ("desktopVersion", trimmed(&self.desktop_version)),
            ("desktopRustVersion", trimmed(&self.desktop_rust_version)),
            ("mobileVersion", trimmed(&self.mobile_version)),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
    }

    pub fn preview(&self, now_iso: String) -> Changelog {
        Changelog {
            id: PREVIEW_CHANGELOG_ID.to_owned(),
            title: trimmed(&self.title).unwrap_or_else(|| t("staff:changelogs.titlePlaceholder")),
            body: trimmed(&self.body).unwrap_or_else(|| t("staff:changelogs.bodyPlaceholder")),
            image_url: self
                .image_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            desktop_version: trimmed(&self.desktop_version),
            desktop_rust_version: trimmed(&self.desktop_rust_version),
            mobile_version: trimmed(&self.mobile_version),
            published_at: now_iso,
        }
    }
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
    fn publish_fields_leave_out_empty_values() {
        let draft = ChangelogDraft {
            title: " Title ".to_owned(),
            body: "Body".to_owned(),
            desktop_version: "6.0.0".to_owned(),
            ..ChangelogDraft::default()
        };
        assert_eq!(
            draft.publish_fields(),
            vec![
                ("title", "Title".to_owned()),
                ("body", "Body".to_owned()),
                ("desktopVersion", "6.0.0".to_owned()),
            ]
        );
    }

    #[test]
    fn preview_shows_the_chosen_image_and_only_real_versions() {
        let draft = ChangelogDraft {
            image_path: Some(PathBuf::from("hero.png")),
            mobile_version: "3.0.0".to_owned(),
            ..ChangelogDraft::default()
        };
        let preview = draft.preview("2025-01-01T00:00:00Z".to_owned());
        assert_eq!(preview.id, PREVIEW_CHANGELOG_ID);
        assert_eq!(preview.image_url.as_deref(), Some("hero.png"));
        assert_eq!(preview.desktop_version, None);
        assert_eq!(preview.mobile_version.as_deref(), Some("3.0.0"));
    }
}
