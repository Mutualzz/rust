pub mod changelog_copy_link_button;
pub mod changelog_detail;
pub mod changelog_row;
pub mod changelog_version_pills;

use std::path::Path;
use std::time::Duration;

use gpui::{App, ImageSource};
use mutualzz_client::changelogs::CHANGELOG_STALE_SECONDS;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{Changelog, RestClient};

use crate::stores::query_client;

pub fn changelog_image_source(image_url: &str) -> ImageSource {
    if image_url.starts_with("http://") || image_url.starts_with("https://") {
        ImageSource::from(image_url.to_owned())
    } else {
        ImageSource::from(Path::new(image_url))
    }
}

pub fn changelog_published_date(changelog: &Changelog) -> String {
    chrono::DateTime::parse_from_rfc3339(&changelog.published_at)
        .map(|time| {
            mutualzz_client::date_format::format_date(
                "MMM D, YYYY",
                &time.with_timezone(&chrono::Local),
            )
        })
        .unwrap_or_default()
}

pub fn changelog_key(changelog_id: &str) -> QueryKey {
    QueryKey::new(["changelog".to_owned(), changelog_id.to_owned()])
}

pub fn ensure_changelog(rest: &RestClient, changelog_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let fetch_id = changelog_id.to_owned();
    query_client::ensure(
        &changelog_key(changelog_id),
        QueryOptions {
            stale_time: Duration::from_secs(CHANGELOG_STALE_SECONDS),
            retry: 0,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let changelog_id = fetch_id.clone();
            async move { rest.changelog(&changelog_id).await }
        },
        cx,
    );
}
