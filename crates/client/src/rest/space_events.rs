use anyhow::Result;

use super::{AvatarFile, RestClient, ensure_success, read_json};
use crate::space_events::{SpaceEvent, SpaceEventBody, SpaceEventInterestedUser};

impl RestClient {
    pub async fn space_events(&self, space_id: &str) -> Result<Vec<SpaceEvent>> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/events", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_event_interested(
        &self,
        space_id: &str,
        event_id: &str,
    ) -> Result<Vec<SpaceEventInterestedUser>> {
        let response = self
            .http
            .get(format!(
                "{}/spaces/{space_id}/events/{event_id}/interested",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn save_space_event(
        &self,
        space_id: &str,
        event_id: Option<&str>,
        body: &SpaceEventBody,
        cover: Option<AvatarFile>,
    ) -> Result<SpaceEvent> {
        let request = match event_id {
            Some(event_id) => self.http.patch(format!(
                "{}/spaces/{space_id}/events/{event_id}",
                self.base_url
            )),
            None => self
                .http
                .post(format!("{}/spaces/{space_id}/events", self.base_url)),
        };
        let request = match cover {
            Some(file) => {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                request.multipart(
                    reqwest::multipart::Form::new()
                        .text("payload", serde_json::to_string(body)?)
                        .part("image", part),
                )
            }
            None => request.json(body),
        };
        read_json(request.send().await?).await
    }

    pub async fn set_space_event_status(
        &self,
        space_id: &str,
        event_id: &str,
        status: u8,
    ) -> Result<SpaceEvent> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/events/{event_id}",
                self.base_url
            ))
            .json(&serde_json::json!({ "status": status }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_space_event(&self, space_id: &str, event_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/events/{event_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn set_space_event_interest(
        &self,
        space_id: &str,
        event_id: &str,
        interested: bool,
    ) -> Result<()> {
        let url = format!(
            "{}/spaces/{space_id}/events/{event_id}/interested/@me",
            self.base_url
        );
        let request = if interested {
            self.http.put(url)
        } else {
            self.http.delete(url)
        };
        ensure_success(request.send().await?).await
    }

    pub fn space_event_cover_url(&self, space_id: &str, hash: &str) -> Option<String> {
        self.space_wide_image_url("event-covers", space_id, hash, None)
    }
}
