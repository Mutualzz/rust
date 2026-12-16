use anyhow::Result;
use mutualzz_protocol::Expression;
use serde_json::json;

use super::{RestClient, ensure_success, read_json};

impl RestClient {
    pub async fn soundboard_sounds(&self, space_id: Option<&str>) -> Result<Vec<Expression>> {
        let mut url = format!("{}/soundboard/sounds", self.base_url);
        if let Some(space_id) = space_id {
            url.push_str(&format!("?spaceId={}", super::url_segment(space_id)));
        }
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn soundboard_top(&self, space_id: &str) -> Result<Vec<String>> {
        let response = self
            .http
            .get(format!(
                "{}/soundboard/top?spaceId={}",
                self.base_url,
                super::url_segment(space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn send_soundboard_sound(&self, channel_id: &str, sound_id: &str) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/channels/{}/send-soundboard-sound",
                self.base_url,
                super::url_segment(channel_id)
            ))
            .json(&json!({ "soundId": sound_id }))
            .send()
            .await?;
        ensure_success(response).await
    }
}
