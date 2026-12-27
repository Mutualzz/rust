use anyhow::Result;

use super::{RestClient, read_json};
use crate::space_rules::SpaceRules;

pub struct UpdateSpaceCommunityRequest {
    pub rules_channel_id: Option<Option<String>>,
    pub locale: Option<Option<String>>,
    pub description: Option<String>,
}

impl RestClient {
    pub async fn space_rules(&self, space_id: &str) -> Result<SpaceRules> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/rules", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn put_space_rules(&self, space_id: &str, rules: &SpaceRules) -> Result<SpaceRules> {
        let response = self
            .http
            .put(format!("{}/spaces/{space_id}/rules", self.base_url))
            .json(rules)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn accept_space_rules(
        &self,
        space_id: &str,
    ) -> Result<mutualzz_protocol::SpaceMember> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/@me/screening",
                self.base_url
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_space_community(
        &self,
        space_id: &str,
        request: UpdateSpaceCommunityRequest,
    ) -> Result<mutualzz_protocol::Space> {
        let mut form = reqwest::multipart::Form::new();
        if let Some(rules_channel_id) = request.rules_channel_id {
            form = form.text("rulesChannelId", rules_channel_id.unwrap_or_default());
        }
        if let Some(locale) = request.locale {
            form = form.text("locale", locale.unwrap_or_default());
        }
        if let Some(description) = request.description {
            form = form.text("description", description);
        }
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }
}
