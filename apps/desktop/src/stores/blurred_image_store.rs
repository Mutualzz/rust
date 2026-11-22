use std::sync::Arc;

use gpui::{App, RenderImage};
use mutualzz_client::profile::image::blurred_backdrop;
use mutualzz_client::query::{QueryKey, QueryOptions};

use crate::stores::query_client;

const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
const BACKDROP_WIDTH: u32 = 64;
const BACKDROP_SIGMA: f32 = 3.0;

fn blurred_image_key(url: &str) -> QueryKey {
    QueryKey::new(["blurred-image", url])
}

pub fn get(url: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = blurred_image_key(url);
    let request_url = url.to_owned();
    query_client::ensure_finished(
        &key,
        QueryOptions::once(),
        move || {
            let request_url = request_url.clone();
            async move {
                let bytes =
                    mutualzz_client::download::download_public(&request_url, MAX_IMAGE_BYTES)
                        .await?;
                Ok(blurred_backdrop(&bytes, BACKDROP_WIDTH, BACKDROP_SIGMA))
            }
        },
        |backdrop, _cx| {
            backdrop
                .and_then(|backdrop| {
                    image::RgbaImage::from_raw(backdrop.width, backdrop.height, backdrop.bgra)
                })
                .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
        },
        cx,
    );
    query_client::data::<Option<Arc<RenderImage>>>(&key, cx)
        .cloned()
        .flatten()
}

pub fn get_file(path: &std::path::Path, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = QueryKey::new([
        "blurred-file".to_owned(),
        path.to_string_lossy().into_owned(),
    ]);
    let request_path = path.to_owned();
    query_client::ensure_finished(
        &key,
        QueryOptions::once(),
        move || {
            let request_path = request_path.clone();
            async move {
                let bytes = tokio::fs::read(&request_path).await?;
                Ok(blurred_backdrop(&bytes, BACKDROP_WIDTH, BACKDROP_SIGMA))
            }
        },
        |backdrop, _cx| {
            backdrop
                .and_then(|backdrop| {
                    image::RgbaImage::from_raw(backdrop.width, backdrop.height, backdrop.bgra)
                })
                .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
        },
        cx,
    );
    query_client::data::<Option<Arc<RenderImage>>>(&key, cx)
        .cloned()
        .flatten()
}
