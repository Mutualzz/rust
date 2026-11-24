use std::sync::{Arc, LazyLock};

use gpui::{AnyElement, App, ElementId, Image, ImageFormat, ObjectFit, div, img, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const MIN_BADGE_HEIGHT: f32 = 30.0;
const CLEAR_SPACE_RATIO: f32 = 0.1;
const BADGE_ASPECT_RATIO: f32 = 104.7746 / 41.0;
const APPLE_MUSIC_URL: &str = "https://music.apple.com";

static BADGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../../../../assets/brands/apple-music-badge.svg").to_vec(),
    ))
});

pub fn apple_music_attribution(
    id: impl Into<ElementId>,
    track_url: Option<String>,
    show_badge: bool,
    show_text: bool,
    cx: &App,
) -> AnyElement {
    let href = track_url
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| APPLE_MUSIC_URL.to_owned());
    let height = MIN_BADGE_HEIGHT;
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(theme_spacing(1.0))
        .when(show_badge, |row| {
            row.child(
                div()
                    .id(id.into())
                    .flex()
                    .flex_none()
                    .p(px(height * CLEAR_SPACE_RATIO))
                    .cursor_pointer()
                    .on_click(move |_event, _window, cx| cx.open_url(&href))
                    .child(
                        img(BADGE.clone())
                            .h(px(height))
                            .w(px(height * BADGE_ASPECT_RATIO))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
        })
        .when(show_text, |row| {
            row.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t("settings:profile.music.courtesyOfItunes")),
            )
        })
        .into_any_element()
}
