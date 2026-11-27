use gpui::{AnyElement, App, ObjectFit, div, img, prelude::*, px};
use mutualzz_client::bridges::minecraft_avatar_url;

use super::cube_avatar;

pub const MINECRAFT_AVATAR_LARGE: f32 = 48.0;

pub fn minecraft_avatar(uuid: Option<&str>, size: f32, cx: &App) -> AnyElement {
    let fallback = cube_avatar(size, cx);
    let Some(uuid) = uuid.filter(|uuid| !uuid.is_empty()) else {
        return fallback();
    };
    div()
        .flex()
        .flex_none()
        .size(px(size))
        .child(
            img(minecraft_avatar_url(uuid))
                .size_full()
                .object_fit(ObjectFit::Contain)
                .with_fallback(fallback),
        )
        .into_any_element()
}
