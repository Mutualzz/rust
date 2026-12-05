use std::borrow::Cow;

use gpui::{App, SharedString};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::{
    DEFAULT_FONT_FAMILY, FontDescription, FontProvider, FontSource, custom_font_family,
    custom_font_id_family, fetch_public, font_source, is_loadable_font_extension, prepare_font,
    stylesheet_fonts, stylesheet_url, web_font_family,
};
use mutualzz_client::query::{QueryKey, QueryOptions};

use crate::fonts::FONT_FAMILY;
use crate::stores::query_client;

fn font_key(source: &FontSource, owner_user_id: Option<&str>) -> QueryKey {
    QueryKey::new(["font".to_owned(), cache_key(source, owner_user_id)])
}

fn cache_key(source: &FontSource, owner_user_id: Option<&str>) -> String {
    match source {
        FontSource::Web {
            family, weights, ..
        } => format!("web:{family}:{weights:?}"),
        FontSource::Custom { hash, .. } => {
            format!("custom:{}:{hash}", owner_user_id.unwrap_or_default())
        }
        FontSource::CustomId { font_id } => format!("custom-id:{font_id}"),
    }
}

pub fn resolved_family(
    value: Option<&str>,
    owner_user_id: Option<&str>,
    cx: &App,
) -> Option<SharedString> {
    let value = value?;
    if value == DEFAULT_FONT_FAMILY {
        return Some(SharedString::new_static(FONT_FAMILY));
    }
    let source = font_source(value)?;
    query_client::data::<Option<SharedString>>(&font_key(&source, owner_user_id), cx)
        .cloned()
        .flatten()
}

async fn prepare(
    bytes: Vec<u8>,
    family: String,
    weight: Option<u16>,
    italic: Option<bool>,
) -> Vec<Vec<u8>> {
    let prepared = tokio::task::spawn_blocking(move || {
        prepare_font(
            &bytes,
            FontDescription {
                family: &family,
                weight,
                italic,
            },
        )
        .inspect_err(|error| eprintln!("failed to prepare font {family}: {error:#}"))
        .unwrap_or_default()
    });
    prepared.await.unwrap_or_default()
}

async fn download_web_font(
    family: &str,
    weights: &[u16],
    provider: FontProvider,
    private_family: &str,
) -> Vec<Vec<u8>> {
    let stylesheet = fetch_public(&stylesheet_url(family, weights, provider))
        .await
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    let mut fonts = Vec::new();
    for font in stylesheet_fonts(&stylesheet, family) {
        if let Ok(bytes) = fetch_public(&font.url).await {
            fonts.extend(
                prepare(
                    bytes,
                    private_family.to_owned(),
                    font.weight,
                    Some(font.italic),
                )
                .await,
            );
        }
    }
    fonts
}

pub fn ensure_font(
    value: Option<&str>,
    owner_user_id: Option<&str>,
    rest: &RestClient,
    cx: &mut App,
) {
    let Some(source) = value
        .filter(|value| *value != DEFAULT_FONT_FAMILY)
        .and_then(font_source)
    else {
        return;
    };
    let key = font_key(&source, owner_user_id);
    let private_family = match &source {
        FontSource::Web { family, .. } => web_font_family(family),
        FontSource::Custom { hash, .. } => {
            custom_font_family(owner_user_id.unwrap_or_default(), hash)
        }
        FontSource::CustomId { font_id } => custom_font_id_family(font_id),
    };
    let custom_url = match &source {
        FontSource::Custom { hash, extension } => owner_user_id
            .filter(|_| is_loadable_font_extension(extension))
            .map(|owner| rest.profile_font_url(owner, hash, extension)),
        FontSource::CustomId { font_id } => Some(rest.font_url(font_id)),
        FontSource::Web { .. } => None,
    };
    query_client::ensure_finished(
        &key,
        QueryOptions::once(),
        move || {
            let source = source.clone();
            let custom_url = custom_url.clone();
            let private_family = private_family.clone();
            async move {
                let fonts = match source {
                    FontSource::Web {
                        family,
                        weights,
                        provider,
                    } => download_web_font(&family, &weights, provider, &private_family).await,
                    FontSource::Custom { .. } | FontSource::CustomId { .. } => match custom_url {
                        Some(url) => match fetch_public(&url).await {
                            Ok(bytes) => prepare(bytes, private_family.clone(), None, None).await,
                            Err(_) => Vec::new(),
                        },
                        None => Vec::new(),
                    },
                };
                Ok((fonts, private_family))
            }
        },
        |(fonts, family), cx| {
            let added = !fonts.is_empty()
                && cx
                    .text_system()
                    .add_fonts(fonts.into_iter().map(Cow::Owned).collect())
                    .inspect_err(|error| eprintln!("failed to add font {family}: {error:#}"))
                    .is_ok();
            added.then(|| SharedString::from(family))
        },
        cx,
    );
}
