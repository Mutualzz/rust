use anyhow::Result;

use super::{RestClient, read_json};
use crate::role_members::{RoleMemberCounts, RoleMembersPage};

impl RestClient {
    pub async fn role_member_counts(&self, space_id: &str) -> Result<RoleMemberCounts> {
        let response = self
            .http
            .get(format!(
                "{}/spaces/{space_id}/roles/member-counts",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn role_members(
        &self,
        space_id: &str,
        role_id: &str,
        offset: usize,
        search: &str,
    ) -> Result<RoleMembersPage> {
        let mut params: Vec<(&str, String)> = vec![("offset", offset.to_string())];
        if !search.is_empty() {
            params.push(("q", search.to_owned()));
        }
        let url = reqwest::Url::parse_with_params(
            &format!(
                "{}/spaces/{space_id}/roles/{role_id}/members",
                self.base_url
            ),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }
}
