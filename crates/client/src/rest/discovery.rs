use anyhow::Result;

use super::{RestClient, ensure_success, read_json};
use crate::discovery::{DiscoverableSpacesPage, ExploreFilters, SpaceDiscoveryState};
use crate::staff::{
    DiscoveryDecision, STAFF_PAGE_LIMIT, StaffDiscoveryApplication, StaffDiscoveryPage,
};

impl RestClient {
    pub async fn discovery_spaces(
        &self,
        filters: &ExploreFilters,
        offset: usize,
    ) -> Result<DiscoverableSpacesPage> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/discovery/spaces", self.base_url),
            filters.params(offset),
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn popular_discovery_spaces(&self, limit: usize) -> Result<DiscoverableSpacesPage> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/discovery/spaces", self.base_url),
            [("sort", "members".to_owned()), ("limit", limit.to_string())],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn join_discoverable_space(&self, space_id: &str) -> Result<()> {
        self.http
            .put(format!("{}/spaces/{space_id}/members", self.base_url))
            .json(&serde_json::json!({ "discovery": true }))
            .send()
            .await
            .map(ensure_success)?
            .await
    }

    pub async fn space_discovery(&self, space_id: &str) -> Result<SpaceDiscoveryState> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/discovery", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn apply_space_discovery(
        &self,
        space_id: &str,
        pitch: &str,
    ) -> Result<SpaceDiscoveryState> {
        let response = self
            .http
            .post(format!("{}/spaces/{space_id}/discovery", self.base_url))
            .json(&serde_json::json!({ "pitch": pitch }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn withdraw_space_discovery(&self, space_id: &str) -> Result<SpaceDiscoveryState> {
        let response = self
            .http
            .delete(format!("{}/spaces/{space_id}/discovery", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_discovery(
        &self,
        status: &str,
        before: Option<&str>,
    ) -> Result<StaffDiscoveryPage> {
        let mut params: Vec<(&str, String)> = vec![("status", status.to_owned())];
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", STAFF_PAGE_LIMIT.to_string()));
        let url =
            reqwest::Url::parse_with_params(&format!("{}/staff/discovery", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_discovery_decide(
        &self,
        application_id: &str,
        decision: DiscoveryDecision,
        reason: Option<&str>,
    ) -> Result<StaffDiscoveryApplication> {
        let body = match reason {
            Some(reason) => serde_json::json!({ "reason": reason }),
            None => serde_json::json!({}),
        };
        let response = self
            .http
            .post(format!(
                "{}/staff/discovery/{application_id}/{}",
                self.base_url,
                decision.path()
            ))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }
}
