use std::borrow::Cow;

use gpui::{App, SharedString};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::{
    FontSource, fetch_public, font_family_name, font_source, is_loadable_font_extension,
    loadable_font_urls, stylesheet_url,
};
use mutualzz_client::query::{QueryKey, QueryOptions};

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
    }
}

pub fn resolved_family(
    value: Option<&str>,
    owner_user_id: Option<&str>,
    cx: &App,
) -> Option<SharedString> {
    let source = font_source(value?)?;
    query_client::data::<Option<SharedString>>(&font_key(&source, owner_user_id), cx)
        .cloned()
        .flatten()
}

async fn download_fonts(urls: Vec<String>) -> Vec<Vec<u8>> {
    let mut fonts = Vec::new();
    for url in urls {
        if let Ok(bytes) = fetch_public(&url).await {
            fonts.push(bytes);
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
    let Some(source) = value.and_then(font_source) else {
        return;
    };
    let key = font_key(&source, owner_user_id);
    let requested_family = match &source {
        FontSource::Web { family, .. } => family.clone(),
        FontSource::Custom { hash, .. } => format!("MutualzzFont-{}", &hash[..16]),
    };
    let custom_url = match &source {
        FontSource::Custom { hash, extension } => owner_user_id
            .filter(|_| is_loadable_font_extension(extension))
            .map(|owner| rest.profile_font_url(owner, hash, extension)),
        FontSource::Web { .. } => None,
    };
    query_client::ensure_finished(
        &key,
        QueryOptions::once(),
        move || {
            let source = source.clone();
            let custom_url = custom_url.clone();
            let requested_family = requested_family.clone();
            async move {
                let fonts = match source {
                    FontSource::Web {
                        family,
                        weights,
                        provider,
                    } => {
                        let stylesheet = fetch_public(&stylesheet_url(&family, &weights, provider))
                            .await
                            .ok()
                            .and_then(|bytes| String::from_utf8(bytes).ok())
                            .unwrap_or_default();
                        download_fonts(loadable_font_urls(&stylesheet)).await
                    }
                    FontSource::Custom { .. } => match custom_url {
                        Some(url) => download_fonts(vec![url]).await,
                        None => Vec::new(),
                    },
                };
                Ok((fonts, requested_family))
            }
        },
        |(fonts, requested_family), cx| {
            let family = fonts
                .iter()
                .find_map(|bytes| font_family_name(bytes))
                .unwrap_or(requested_family);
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
