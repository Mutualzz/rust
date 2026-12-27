use anyhow::Result;

use super::{RestClient, read_json};
use crate::space_insights::SpaceInsights;

impl RestClient {
    pub async fn space_insights(&self, space_id: &str, range: u16) -> Result<SpaceInsights> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/spaces/{space_id}/insights", self.base_url),
            [("range", range.to_string())],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }
}
