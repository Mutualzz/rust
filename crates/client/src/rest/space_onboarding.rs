use anyhow::Result;

use super::{RestClient, read_json};
use crate::space_onboarding::SpaceOnboarding;

impl RestClient {
    pub async fn space_onboarding(&self, space_id: &str) -> Result<SpaceOnboarding> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/onboarding", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn put_member_onboarding(
        &self,
        space_id: &str,
        option_ids: &[String],
    ) -> Result<SpaceOnboarding> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/@me/onboarding",
                self.base_url
            ))
            .json(&serde_json::json!({ "optionIds": option_ids }))
            .send()
            .await?;
        read_json(response).await
    }

    pub fn space_guide_banner_url(&self, space_id: &str, banner: Option<&str>) -> Option<String> {
        self.space_wide_image_url("guide-banners", space_id, banner?, None)
    }

    pub fn space_guide_resource_url(&self, space_id: &str, hash: &str) -> Option<String> {
        self.space_wide_image_url("guide-resources", space_id, hash, None)
    }
}

impl RestClient {
    pub async fn put_space_onboarding(
        &self,
        space_id: &str,
        body: &crate::onboarding_draft::OnboardingBody,
    ) -> Result<SpaceOnboarding> {
        let response = self
            .http
            .put(format!("{}/spaces/{space_id}/onboarding", self.base_url))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }
}
