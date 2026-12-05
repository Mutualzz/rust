use anyhow::Result;

use super::{Changelog, RestClient, ensure_success, read_json};
use crate::changelogs::{CHANGELOG_HISTORY_PAGE_LIMIT, ChangelogPlatform, UnseenChangelog};

impl RestClient {
    pub async fn unseen_changelog(
        &self,
        platform: ChangelogPlatform,
        version: &str,
    ) -> Result<Option<UnseenChangelog>> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/changelogs/unseen", self.base_url),
            [("platform", platform.query_value()), ("version", version)],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn ack_changelog(&self, changelog_id: &str) -> Result<()> {
        let response = self
            .http
            .post(format!("{}/changelogs/{changelog_id}/ack", self.base_url))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn changelogs(
        &self,
        platform: ChangelogPlatform,
        version: &str,
        before: Option<&str>,
    ) -> Result<Vec<Changelog>> {
        let mut params: Vec<(&str, String)> = vec![
            ("platform", platform.query_value().to_owned()),
            ("version", version.to_owned()),
            ("limit", CHANGELOG_HISTORY_PAGE_LIMIT.to_string()),
        ];
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        let url =
            reqwest::Url::parse_with_params(&format!("{}/changelogs", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn changelog(&self, changelog_id: &str) -> Result<Changelog> {
        let response = self
            .http
            .get(format!("{}/changelogs/{changelog_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }
}
