use anyhow::Result;

use super::{RestClient, ensure_success, read_json};
use crate::fonts::library::{
    ApiFont, FONT_LIBRARY_PAGE_SIZE, FontLibraryPage, FontLicenseKind, LibrarySort, MyFonts,
    font_mime_type,
};

impl RestClient {
    pub async fn my_fonts(&self) -> Result<MyFonts> {
        let response = self
            .http
            .get(format!("{}/@me/fonts", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn font_library(
        &self,
        query: &str,
        sort: LibrarySort,
        offset: usize,
    ) -> Result<FontLibraryPage> {
        let mut params: Vec<(&str, String)> = vec![
            ("limit", FONT_LIBRARY_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
            ("sort", sort.value().to_owned()),
        ];
        if !query.is_empty() {
            params.push(("query", query.to_owned()));
        }
        let url =
            reqwest::Url::parse_with_params(&format!("{}/fonts/library", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn upload_font_path(&self, path: std::path::PathBuf) -> Result<ApiFont> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("font")
            .to_owned();
        let bytes = tokio::fs::read(&path).await?;
        let content_type = font_mime_type(&filename)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                mime_guess::from_path(&path)
                    .first_or_octet_stream()
                    .to_string()
            });
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(filename)
            .mime_str(&content_type)?;
        let response = self
            .http
            .post(format!("{}/@me/fonts", self.base_url))
            .multipart(reqwest::multipart::Form::new().part("file", part))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn publish_font(
        &self,
        font_id: &str,
        declared_license: Option<FontLicenseKind>,
    ) -> Result<()> {
        let body = match declared_license {
            Some(license) => serde_json::json!({
                "licenseKind": license.value(),
                "confirmRights": true,
            }),
            None => serde_json::json!({}),
        };
        let response = self
            .http
            .put(format!("{}/@me/fonts/{font_id}/publish", self.base_url))
            .json(&body)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn unpublish_font(&self, font_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/fonts/{font_id}/publish", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_font(&self, font_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/fonts/{font_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn save_font(&self, font_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!("{}/@me/fonts/saved/{font_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn unsave_font(&self, font_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/fonts/saved/{font_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }
}
