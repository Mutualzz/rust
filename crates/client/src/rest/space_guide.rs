use anyhow::Result;

use super::{AvatarFile, RestClient, SpaceImageChange, ensure_success, read_json};
use crate::guide_draft::GuideBody;
use crate::space_guide::SpaceGuide;

impl RestClient {
    pub async fn space_guide(&self, space_id: &str) -> Result<SpaceGuide> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/guide", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn complete_guide_todo(&self, space_id: &str, todo_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/@me/guide/todos/{todo_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn put_space_guide(
        &self,
        space_id: &str,
        body: &GuideBody,
        resource_images: Vec<(usize, AvatarFile)>,
    ) -> Result<SpaceGuide> {
        let request = self
            .http
            .put(format!("{}/spaces/{space_id}/guide", self.base_url));
        let request = if resource_images.is_empty() {
            request.json(body)
        } else {
            let mut form =
                reqwest::multipart::Form::new().text("payload", serde_json::to_string(body)?);
            for (index, file) in resource_images {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                form = form.part(format!("resourceImage{index}"), part);
            }
            request.multipart(form)
        };
        read_json(request.send().await?).await
    }

    pub async fn update_space_guide_banner(
        &self,
        space_id: &str,
        change: SpaceImageChange,
    ) -> Result<mutualzz_protocol::Space> {
        let form = match change {
            SpaceImageChange::Keep => return Err(anyhow::anyhow!("no guide banner change")),
            SpaceImageChange::Remove => reqwest::multipart::Form::new().text("guideBanner", ""),
            SpaceImageChange::Upload(file) => {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                reqwest::multipart::Form::new().part("guideBanner", part)
            }
        };
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }
}
