use anyhow::Result;
use mutualzz_protocol::{ApiCosmetic, ApiCosmeticAsset, CosmeticKind, CosmeticSpec};
use serde::{Deserialize, Serialize};

use super::{RestClient, ensure_success, read_json};

pub const COSMETIC_LIBRARY_PAGE_SIZE: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CosmeticLibrarySort {
    Popular,
    New,
}

impl CosmeticLibrarySort {
    pub fn value(self) -> &'static str {
        match self {
            Self::Popular => "popular",
            Self::New => "new",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticLibraryPage {
    #[serde(default)]
    pub cosmetics: Vec<ApiCosmetic>,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyCosmetics {
    #[serde(default)]
    pub cosmetics: Vec<ApiCosmetic>,
    #[serde(default)]
    pub saved: Vec<ApiCosmetic>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct CosmeticBatch {
    #[serde(default)]
    cosmetics: Vec<ApiCosmetic>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticBody<'body> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<CosmeticKind>,
    pub name: &'body str,
    pub description: Option<&'body str>,
    pub spec: &'body CosmeticSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CosmeticEquipValue {
    Cosmetic(String),
    None,
    Main,
}

impl CosmeticEquipValue {
    fn to_json(&self) -> serde_json::Value {
        match self {
            Self::Cosmetic(cosmetic_id) => serde_json::Value::String(cosmetic_id.clone()),
            Self::None => serde_json::Value::Null,
            Self::Main => serde_json::Value::String("main".to_owned()),
        }
    }
}

impl RestClient {
    pub fn cosmetic_asset_url(&self, asset_id: &str, animated: bool) -> String {
        if animated {
            format!("{}/cosmetics/{asset_id}", self.cdn_url)
        } else {
            format!("{}/cosmetics/{asset_id}?static=true", self.cdn_url)
        }
    }

    pub async fn cosmetics_by_id(&self, cosmetic_ids: &[String]) -> Result<Vec<ApiCosmetic>> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/cosmetics", self.base_url),
            [("ids", cosmetic_ids.join(","))],
        )?;
        let response = self.http.get(url).send().await?;
        Ok(read_json::<CosmeticBatch>(response).await?.cosmetics)
    }

    pub async fn cosmetic_library(
        &self,
        kind: CosmeticKind,
        query: &str,
        sort: CosmeticLibrarySort,
        offset: usize,
    ) -> Result<CosmeticLibraryPage> {
        let mut params: Vec<(&str, String)> = vec![
            ("kind", kind.value().to_owned()),
            ("sort", sort.value().to_owned()),
            ("limit", COSMETIC_LIBRARY_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        if !query.is_empty() {
            params.push(("query", query.to_owned()));
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/cosmetics/library", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn my_cosmetics(&self) -> Result<MyCosmetics> {
        let response = self
            .http
            .get(format!("{}/@me/cosmetics", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_cosmetic(&self, body: &CosmeticBody<'_>) -> Result<ApiCosmetic> {
        let response = self
            .http
            .post(format!("{}/@me/cosmetics", self.base_url))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_cosmetic(
        &self,
        cosmetic_id: &str,
        body: &CosmeticBody<'_>,
    ) -> Result<ApiCosmetic> {
        let response = self
            .http
            .patch(format!("{}/@me/cosmetics/{cosmetic_id}", self.base_url))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_cosmetic(&self, cosmetic_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/cosmetics/{cosmetic_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn publish_cosmetic(&self, cosmetic_id: &str) -> Result<ApiCosmetic> {
        let response = self
            .http
            .put(format!(
                "{}/@me/cosmetics/{cosmetic_id}/publish",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unpublish_cosmetic(&self, cosmetic_id: &str) -> Result<ApiCosmetic> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/cosmetics/{cosmetic_id}/publish",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn save_cosmetic(&self, cosmetic_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/@me/cosmetics/saved/{cosmetic_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn unsave_cosmetic(&self, cosmetic_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/cosmetics/saved/{cosmetic_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn remix_cosmetic(&self, cosmetic_id: &str) -> Result<ApiCosmetic> {
        let response = self
            .http
            .post(format!("{}/cosmetics/{cosmetic_id}/remix", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn equip_cosmetic(
        &self,
        kind: CosmeticKind,
        value: &CosmeticEquipValue,
        space_id: Option<&str>,
    ) -> Result<()> {
        let path = match space_id {
            Some(space_id) => format!("{}/@me/cosmetics/equipped/spaces/{space_id}", self.base_url),
            None => format!("{}/@me/cosmetics/equipped", self.base_url),
        };
        let mut body = serde_json::Map::new();
        body.insert(kind.value().to_owned(), value.to_json());
        let response = self.http.put(path).json(&body).send().await?;
        ensure_success(response).await
    }

    pub async fn upload_cosmetic_asset(
        &self,
        kind: CosmeticKind,
        path: std::path::PathBuf,
    ) -> Result<ApiCosmeticAsset> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("image")
            .to_owned();
        let bytes = tokio::fs::read(&path).await?;
        let content_type = mime_guess::from_path(&path)
            .first_or_octet_stream()
            .to_string();
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(filename)
            .mime_str(&content_type)?;
        let form = reqwest::multipart::Form::new()
            .text("kind", kind.value().to_owned())
            .part("file", part);
        let response = self
            .http
            .post(format!("{}/@me/cosmetics/assets", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equip_values_serialize_like_electron() {
        assert_eq!(
            CosmeticEquipValue::Cosmetic("7".to_owned()).to_json(),
            serde_json::json!("7")
        );
        assert_eq!(CosmeticEquipValue::None.to_json(), serde_json::Value::Null);
        assert_eq!(
            CosmeticEquipValue::Main.to_json(),
            serde_json::json!("main")
        );
    }

    #[test]
    fn create_body_includes_kind_and_update_body_does_not() {
        let spec = CosmeticSpec::default();
        let create = CosmeticBody {
            kind: Some(CosmeticKind::ProfileFrame),
            name: "Frame",
            description: None,
            spec: &spec,
        };
        let update = CosmeticBody {
            kind: None,
            ..create.clone()
        };
        assert_eq!(
            serde_json::to_value(&create).unwrap()["kind"],
            "profileFrame"
        );
        assert!(serde_json::to_value(&update).unwrap().get("kind").is_none());
    }
}
