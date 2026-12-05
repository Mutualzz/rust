use anyhow::Result;
use mutualzz_protocol::ApiTheme;
use serde::Deserialize;

use super::{RestClient, ensure_success, read_json};
use crate::fonts::library::LibrarySort;

pub const THEME_LIBRARY_PAGE_SIZE: usize = 30;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeLibraryPage {
    #[serde(default)]
    pub themes: Vec<ApiTheme>,
    #[serde(default)]
    pub has_more: bool,
}

fn theme_path(base_url: &str, theme_id: &str, space_id: Option<&str>) -> String {
    match space_id {
        Some(space_id) => format!("{base_url}/spaces/{space_id}/themes/{theme_id}"),
        None => format!("{base_url}/@me/themes/{theme_id}"),
    }
}

impl RestClient {
    pub async fn theme_library(
        &self,
        query: &str,
        kind: Option<&str>,
        style: Option<&str>,
        sort: LibrarySort,
        offset: usize,
    ) -> Result<ThemeLibraryPage> {
        let mut params: Vec<(&str, String)> = vec![
            ("limit", THEME_LIBRARY_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
            ("sort", sort.value().to_owned()),
        ];
        if !query.is_empty() {
            params.push(("query", query.to_owned()));
        }
        if let Some(kind) = kind {
            params.push(("type", kind.to_owned()));
        }
        if let Some(style) = style {
            params.push(("style", style.to_owned()));
        }
        let url =
            reqwest::Url::parse_with_params(&format!("{}/themes/library", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn library_theme(&self, theme_id: &str) -> Result<ApiTheme> {
        let response = self
            .http
            .get(format!("{}/themes/{theme_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn save_theme(&self, theme_id: &str) -> Result<ApiTheme> {
        let response = self
            .http
            .put(format!("{}/@me/themes/saved/{theme_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await?;
        self.library_theme(theme_id).await
    }

    pub async fn unsave_theme(&self, theme_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/themes/saved/{theme_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn remix_theme(&self, theme_id: &str, space_id: Option<&str>) -> Result<ApiTheme> {
        let body = match space_id {
            Some(space_id) => serde_json::json!({ "spaceId": space_id }),
            None => serde_json::json!({}),
        };
        let response = self
            .http
            .post(format!("{}/themes/{theme_id}/remix", self.base_url))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn publish_theme(&self, theme_id: &str, space_id: Option<&str>) -> Result<ApiTheme> {
        let response = self
            .http
            .put(format!(
                "{}/publish",
                theme_path(&self.base_url, theme_id, space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unpublish_theme(
        &self,
        theme_id: &str,
        space_id: Option<&str>,
    ) -> Result<ApiTheme> {
        let response = self
            .http
            .delete(format!(
                "{}/publish",
                theme_path(&self.base_url, theme_id, space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }
}
