use gpui::{
    AnyElement, App, Hsla, ImageSource, ImgResourceLoader, ObjectFit, Window, div, img, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::games::is_registered_application_id;
use mutualzz_client::presence::PresenceActivity;
use mutualzz_ui::icon_slot;
use mutualzz_ui_core::hex;

use crate::stores::game_store::GameStore;

const CDN_ICON_SIZES: [u32; 7] = [16, 32, 64, 128, 256, 512, 1024];
const MIN_CATALOG_ICON_SIZE: f32 = 32.0;
const BADGE_MIN_SIZE: f32 = 32.0;
const BADGE_RATIO: f32 = 0.36;
const BADGE_ICON_RATIO: f32 = 0.9;
const BADGE_OFFSET: f32 = -3.0;
const DEFAULT_RADIUS: f32 = 4.0;

pub fn igdb_icon_url(image_id: &str) -> String {
    format!("https://images.igdb.com/igdb/image/upload/t_thumb/{image_id}.jpg")
}

pub fn nearest_icon_size(size: f32) -> u32 {
    CDN_ICON_SIZES
        .iter()
        .copied()
        .min_by(|first, second| {
            (*first as f32 - size)
                .abs()
                .total_cmp(&(*second as f32 - size).abs())
        })
        .unwrap_or(64)
}

fn media_app_icon(application_id: &str) -> Option<(IconName, &'static str)> {
    match application_id {
        "spotify" => Some((IconName::SpotifyLogo, "#1DB954")),
        "apple-music" => Some((IconName::AppleLogo, "#FA2D48")),
        "amazon-music" => Some((IconName::AmazonLogo, "#25D1DA")),
        "youtube-music" => Some((IconName::YoutubeLogo, "#FF0033")),
        _ => None,
    }
}

pub fn presence_icon_name(activity_type: &str) -> IconName {
    match activity_type {
        "playing" => IconName::GameController,
        "listening" => IconName::Headphones,
        _ => IconName::Notepad,
    }
}

fn playing_icon_url(
    activity: &PresenceActivity,
    size: f32,
    rest: &RestClient,
    cx: &App,
) -> Option<String> {
    let cdn_size = nearest_icon_size(size.max(MIN_CATALOG_ICON_SIZE));
    let store = cx.global::<GameStore>();
    let name = activity.name.as_deref().unwrap_or_default();
    if let Some(application_id) = activity.application_id.as_deref().map(str::trim) {
        if is_registered_application_id(application_id) {
            return Some(rest.app_icon_url(application_id, cdn_size));
        }
        if let Some(official) = store.official_by_id(application_id) {
            return Some(rest.app_icon_url(&official.id, cdn_size));
        }
        if let Some(image_id) = store
            .custom_by_id(application_id)
            .and_then(|custom| store.icon_image_id(&custom.id))
        {
            return Some(igdb_icon_url(&image_id));
        }
    }
    if let Some(official) = store.official_by_name(name) {
        return Some(rest.app_icon_url(&official.id, cdn_size));
    }
    store
        .custom_by_name(name)
        .and_then(|custom| store.icon_image_id(&custom.id))
        .map(|image_id| igdb_icon_url(&image_id))
}

pub fn activity_icon_url(
    activity: &PresenceActivity,
    size: f32,
    rest: &RestClient,
    cx: &App,
) -> Option<String> {
    let asset_url = activity
        .assets
        .as_ref()
        .and_then(|assets| assets.get("largeImageUrl"))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_owned);
    if asset_url.is_some() {
        return asset_url;
    }
    if activity.activity_type != "playing" {
        return None;
    }
    playing_icon_url(activity, size, rest, cx).or_else(|| {
        activity
            .name
            .as_deref()
            .and_then(|name| crate::stores::game_icon_store::peek(name.trim(), cx))
    })
}

pub fn request_fallback_icons<'activity>(
    activities: impl IntoIterator<Item = &'activity PresenceActivity>,
    rest: &RestClient,
    cx: &mut App,
) {
    let missing: Vec<String> = activities
        .into_iter()
        .filter(|activity| activity.activity_type == "playing")
        .filter(|activity| activity_icon_url(activity, MIN_CATALOG_ICON_SIZE, rest, cx).is_none())
        .filter_map(|activity| activity.name.clone())
        .collect();
    for name in missing {
        crate::stores::game_icon_store::request(&name, rest, cx);
    }
}

pub fn activity_icon(
    activity: &PresenceActivity,
    size: f32,
    color: Hsla,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    activity_icon_rounded(activity, size, color, DEFAULT_RADIUS, rest, cx)
}

pub fn activity_icon_rounded(
    activity: &PresenceActivity,
    size: f32,
    color: Hsla,
    radius: f32,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let media_app = (activity.activity_type == "listening")
        .then(|| activity.application_id.as_deref().and_then(media_app_icon))
        .flatten();
    if let Some(url) = activity_icon_url(activity, size, rest, cx) {
        return ActivityImage {
            url,
            size,
            radius,
            color,
            fallback_name: presence_icon_name(&activity.activity_type),
            media_app,
        }
        .into_any_element();
    }
    placeholder_icon(
        media_app,
        presence_icon_name(&activity.activity_type),
        size,
        color,
    )
}

fn placeholder_icon(
    media_app: Option<(IconName, &'static str)>,
    fallback_name: IconName,
    size: f32,
    color: Hsla,
) -> AnyElement {
    let (name, color) = match media_app {
        Some((brand_icon, brand_color)) => (brand_icon, hex(brand_color)),
        None => (fallback_name, color),
    };
    icon_slot(
        size,
        Icon::new(name)
            .weight(Weight::Fill)
            .size(px(size))
            .color(color),
    )
    .into_any_element()
}

#[derive(IntoElement)]
struct ActivityImage {
    url: String,
    size: f32,
    radius: f32,
    color: Hsla,
    fallback_name: IconName,
    media_app: Option<(IconName, &'static str)>,
}

impl RenderOnce for ActivityImage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let source = ImageSource::from(self.url);
        if let ImageSource::Resource(resource) = &source
            && let Some(Err(_)) = window.use_asset::<ImgResourceLoader>(resource, cx)
        {
            return placeholder_icon(self.media_app, self.fallback_name, size, self.color);
        }
        let image = img(source)
            .flex_none()
            .size(px(size))
            .rounded(px(self.radius))
            .object_fit(ObjectFit::Cover);
        let Some((badge_icon, badge_color)) = self.media_app.filter(|_| size >= BADGE_MIN_SIZE)
        else {
            return image.into_any_element();
        };
        let badge_size = (size * BADGE_RATIO).round();
        div()
            .relative()
            .flex_none()
            .child(image)
            .child(
                div()
                    .absolute()
                    .right(px(BADGE_OFFSET))
                    .bottom(px(BADGE_OFFSET))
                    .size(px(badge_size))
                    .rounded_full()
                    .bg(hex("#000000"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(badge_icon)
                            .weight(Weight::Fill)
                            .size(px((badge_size * BADGE_ICON_RATIO).round()))
                            .color(hex(badge_color)),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_sizes_snap_to_the_cdn_list() {
        assert_eq!(nearest_icon_size(32.0), 32);
        assert_eq!(nearest_icon_size(48.0), 32);
        assert_eq!(nearest_icon_size(50.0), 64);
        assert_eq!(nearest_icon_size(2000.0), 1024);
    }
}
