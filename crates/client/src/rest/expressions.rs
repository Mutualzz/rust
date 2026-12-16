use anyhow::Result;

use super::{RestClient, read_json};
use crate::expressions::TopExpressions;

impl RestClient {
    pub async fn top_expressions(&self, space_id: &str) -> Result<TopExpressions> {
        let response = self
            .http
            .get(format!(
                "{}/expressions/top?spaceId={}",
                self.base_url,
                super::url_segment(space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }
}
