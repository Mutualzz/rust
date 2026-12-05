use mutualzz_i18n::t_args;
use serde::Deserialize;

use crate::Changelog;

pub const CHANGELOG_HISTORY_PAGE_LIMIT: usize = 25;
pub const CHANGELOG_STALE_SECONDS: u64 = 5 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangelogPlatform {
    Desktop,
    DesktopRust,
    Mobile,
}

pub const CHANGELOG_PLATFORM: ChangelogPlatform = ChangelogPlatform::DesktopRust;

pub const ALL_CHANGELOG_PLATFORMS: [ChangelogPlatform; 3] = [
    ChangelogPlatform::Desktop,
    ChangelogPlatform::DesktopRust,
    ChangelogPlatform::Mobile,
];

impl ChangelogPlatform {
    pub fn query_value(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::DesktopRust => "desktopRust",
            Self::Mobile => "mobile",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnseenChangelog {
    #[serde(flatten)]
    pub changelog: Changelog,
    #[serde(default)]
    pub missed_count: u32,
}

pub fn changelog_version_for(changelog: &Changelog, platform: ChangelogPlatform) -> Option<&str> {
    match platform {
        ChangelogPlatform::Desktop => changelog.desktop_version.as_deref(),
        ChangelogPlatform::DesktopRust => changelog.desktop_rust_version.as_deref(),
        ChangelogPlatform::Mobile => changelog.mobile_version.as_deref(),
    }
    .filter(|version| !version.is_empty())
}

pub fn changelog_version_label(version: &str, platform: ChangelogPlatform, named: bool) -> String {
    if !named {
        return format!("v{version}");
    }
    t_args(
        &format!("common:changelog.platforms.{}", platform.query_value()),
        &[("version", &version)],
    )
}

pub fn is_newer_changelog(changelog_id: &str, seen_watermark: Option<&str>) -> bool {
    let Some(watermark) = seen_watermark.and_then(|watermark| watermark.parse::<u64>().ok()) else {
        return false;
    };
    changelog_id
        .parse::<u64>()
        .is_ok_and(|changelog_id| changelog_id > watermark)
}

pub fn next_changelog_history_before(page: &[Changelog]) -> Option<String> {
    (page.len() == CHANGELOG_HISTORY_PAGE_LIMIT)
        .then(|| page.last().map(|changelog| changelog.id.clone()))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changelog(id: &str) -> Changelog {
        Changelog {
            id: id.to_owned(),
            title: String::new(),
            body: String::new(),
            image_url: None,
            desktop_version: Some("6.0.0".to_owned()),
            desktop_rust_version: Some(String::new()),
            mobile_version: None,
            published_at: String::new(),
        }
    }

    #[test]
    fn only_changelogs_after_the_watermark_are_new() {
        assert!(is_newer_changelog("20", Some("10")));
        assert!(!is_newer_changelog("10", Some("10")));
        assert!(!is_newer_changelog("5", Some("10")));
        assert!(!is_newer_changelog("20", None));
    }

    #[test]
    fn empty_versions_count_as_missing() {
        let entry = changelog("1");
        assert_eq!(
            changelog_version_for(&entry, ChangelogPlatform::Desktop),
            Some("6.0.0")
        );
        assert_eq!(
            changelog_version_for(&entry, ChangelogPlatform::DesktopRust),
            None
        );
        assert_eq!(
            changelog_version_for(&entry, ChangelogPlatform::Mobile),
            None
        );
    }

    #[test]
    fn a_single_platform_shows_a_plain_version() {
        assert_eq!(
            changelog_version_label("7.1.0", ChangelogPlatform::DesktopRust, false),
            "v7.1.0"
        );
    }

    #[test]
    fn unseen_reads_the_missed_count_and_defaults_to_zero() {
        let with_count: UnseenChangelog = serde_json::from_value(serde_json::json!({
            "id": "1", "title": "t", "body": "b", "publishedAt": "2026-01-01T00:00:00Z",
            "missedCount": 2
        }))
        .unwrap();
        assert_eq!(with_count.missed_count, 2);
        let without: UnseenChangelog = serde_json::from_value(serde_json::json!({
            "id": "1", "title": "t", "body": "b", "publishedAt": "2026-01-01T00:00:00Z"
        }))
        .unwrap();
        assert_eq!(without.missed_count, 0);
    }
}
