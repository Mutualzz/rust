use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Corners, ElementId, FontWeight, ImgResourceLoader, ObjectFit,
    Resource, SharedString, SharedUri, Window, canvas, div, hsla, img, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::MessageEmbed;
use mutualzz_ui::{ActiveTheme, StyledTypography, Tooltip};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing};

use crate::components::message::message_embed_spoiler::{
    EmbedSpoiler, RevealHandler, message_embed_spoiler,
};
use crate::components::message::nsfw_media_blur::{
    NsfwBlurProps, nsfw_blur_revealed, nsfw_media_blur,
};
use crate::components::paper::{self, paper};
use crate::stores::web_embed_store::{self, WebEmbedPlacement};

const CARD_WIDTH: f32 = 432.0;
const CARD_RADIUS: f32 = 6.0;
const CARD_ACCENT_WIDTH: f32 = 4.0;
const CARD_BORDER_WIDTH: f32 = 1.0;
const CARD_ICON_SIZE: f32 = 16.0;
const CARD_ICON_RADIUS: f32 = 4.0;
const CARD_IMAGE_MAX_HEIGHT: f32 = 300.0;
const CARD_IMAGE_RADIUS: f32 = 4.0;
const CARD_IMAGE_MARGIN_TOP: f32 = 1.0;
const DESCRIPTION_LINE_CLAMP: usize = 4;
const GIF_MAX_WIDTH: f32 = 400.0;
const GIF_MAX_HEIGHT: f32 = 300.0;
const COMMENT_GIF_MAX_WIDTH: f32 = 280.0;
const COMMENT_GIF_MAX_HEIGHT: f32 = 220.0;
const COMPACT_YOUTUBE_ASPECT_RATIO: f32 = 16.0 / 9.0;
const GIF_FALLBACK_WIDTH: f32 = 160.0;
const GIF_FALLBACK_HEIGHT: f32 = 120.0;
const GIF_RADIUS: f32 = 8.0;
const FAVORITE_BUTTON_SIZE: f32 = 28.0;
const FAVORITE_BUTTON_OFFSET: f32 = 1.5;
const DOWNLOAD_BUTTON_OFFSET: f32 = 2.5;
const FAVORITE_BUTTON_RADIUS: f32 = 6.0;
const FAVORITE_ICON_SIZE: f32 = 14.0;
const FAVORITE_BACKGROUND_ALPHA: f32 = 0.5;
const FAVORITE_HOVER_BACKGROUND_ALPHA: f32 = 0.75;
const SPOILER_RADIUS: f32 = 8.0;
const SPOTIFY_WIDTH: f32 = 400.0;
const SPOTIFY_HEIGHT: f32 = 80.0;
const SPOTIFY_RADIUS: f32 = 8.0;
const YOUTUBE_WIDTH: f32 = 560.0;
const YOUTUBE_HEIGHT: f32 = 315.0;
const YOUTUBE_RADIUS: f32 = 8.0;
const YOUTUBE_BORDER: f32 = 1.0;
const APPLE_MAX_WIDTH: f32 = 660.0;
const APPLE_SONG_HEIGHT: f32 = 175.0;
const APPLE_COLLECTION_HEIGHT: f32 = 450.0;
const APPLE_RADIUS: f32 = 10.0;

pub type FavoriteToggle = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct EmbedProps<'a> {
    pub key: String,
    pub revealed: bool,
    pub on_reveal: RevealHandler,
    pub autoplay: bool,
    pub favorite_gifs: &'a [String],
    pub on_toggle_favorite: FavoriteToggle,
    pub compact: bool,
    pub nsfw_blur: bool,
}

pub fn hostname_of(url: &str) -> Option<String> {
    let after_scheme = url.split_once("://")?.1;
    let host = after_scheme
        .split(['/', '?', '#'])
        .next()?
        .rsplit('@')
        .next()?
        .split(':')
        .next()?;
    if host.is_empty() {
        return None;
    }
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

pub fn is_video_url(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    path.ends_with(".mp4") || path.ends_with(".webm")
}

pub fn contained_size(natural: Option<(f32, f32)>, max_width: f32, max_height: f32) -> (f32, f32) {
    let Some((width, height)) = natural.filter(|(width, height)| *width > 0.0 && *height > 0.0)
    else {
        return (
            max_width.min(GIF_FALLBACK_WIDTH),
            max_height.min(GIF_FALLBACK_HEIGHT),
        );
    };
    let scale = (max_width / width).min(max_height / height).min(1.0);
    (
        (width * scale).round().max(1.0),
        (height * scale).round().max(1.0),
    )
}

fn footer_text(embed: &MessageEmbed) -> Option<String> {
    let timestamp = embed.timestamp.and_then(|milliseconds| {
        chrono::DateTime::from_timestamp_millis(milliseconds as i64).map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%-m/%-d/%Y, %-I:%M:%S %p")
                .to_string()
        })
    });
    let parts: Vec<String> = embed
        .footer
        .as_ref()
        .map(|footer| footer.text.clone())
        .into_iter()
        .chain(timestamp)
        .filter(|part| !part.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" • "))
}

fn open_link(id: ElementId, url: Option<String>, child: impl IntoElement) -> AnyElement {
    match url {
        Some(url) => div()
            .id(id)
            .cursor_pointer()
            .hover(|style| style.underline())
            .on_click(move |_event, _window, cx| cx.open_url(&url))
            .child(child)
            .into_any_element(),
        None => child.into_any_element(),
    }
}

pub fn message_embed(
    embed: &MessageEmbed,
    props: EmbedProps,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !props.nsfw_blur {
        return embed_content(embed, props, window, cx);
    }
    let blur_key = format!("nsfw-{}", props.key);
    let covered = !nsfw_blur_revealed(&blur_key, window, cx);
    let content = if covered {
        covered_embed_content(embed, props, window, cx)?
    } else {
        embed_content(embed, props, window, cx)?
    };
    Some(nsfw_media_blur(
        NsfwBlurProps::new(blur_key),
        content,
        window,
        cx,
    ))
}

fn covered_embed_content(
    embed: &MessageEmbed,
    props: EmbedProps,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if embed.embed_type == "post" {
        return None;
    }
    if embed.embed_type == "gifv" {
        return gif_embed(embed, &props, window, cx);
    }
    rich_embed(embed, &props.key, props.compact, cx)
}

fn embed_content(
    embed: &MessageEmbed,
    props: EmbedProps,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if let Some(player) = web_player(embed, &props, cx) {
        let key = props.key.clone();
        return Some(message_embed_spoiler(
            EmbedSpoiler {
                key: &key,
                spoiler: embed.spoiler,
                revealed: props.revealed,
                border_radius: player.radius,
                on_reveal: props.on_reveal,
            },
            player.element,
            window,
            cx,
        ));
    }
    if embed.embed_type == "post" {
        return None;
    }
    let content = if embed.embed_type == "gifv" {
        gif_embed(embed, &props, window, cx)?
    } else {
        rich_embed(embed, &props.key, props.compact, cx)?
    };
    let key = props.key.clone();
    Some(message_embed_spoiler(
        EmbedSpoiler {
            key: &key,
            spoiler: embed.spoiler,
            revealed: props.revealed,
            border_radius: SPOILER_RADIUS,
            on_reveal: props.on_reveal,
        },
        content,
        window,
        cx,
    ))
}

fn rich_embed(embed: &MessageEmbed, key: &str, compact: bool, cx: &App) -> Option<AnyElement> {
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    let accent = embed
        .color
        .as_deref()
        .and_then(parse_color)
        .unwrap_or(theme.colors.primary);
    let site_name = embed
        .author
        .as_ref()
        .map(|author| author.name.clone())
        .filter(|name| !name.is_empty())
        .or_else(|| embed.url.as_deref().and_then(hostname_of));
    let site_url = embed
        .author
        .as_ref()
        .and_then(|author| author.url.clone())
        .or_else(|| embed.url.clone());
    let footer = footer_text(embed);
    let title = embed.title.clone().filter(|title| !title.is_empty());
    let description = embed
        .description
        .clone()
        .filter(|description| !description.is_empty());
    let image = embed
        .image
        .clone()
        .filter(|image| !image.is_empty() && embed.media.is_none());
    if site_name.is_none()
        && title.is_none()
        && description.is_none()
        && embed.image.is_none()
        && footer.is_none()
    {
        return None;
    }

    let site_row = site_name.map(|name| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .min_w_0()
            .children(
                embed
                    .author
                    .as_ref()
                    .and_then(|author| author.icon_url.clone())
                    .map(|icon| {
                        img(icon)
                            .flex_none()
                            .size(px(CARD_ICON_SIZE))
                            .rounded(px(CARD_ICON_RADIUS))
                    }),
            )
            .child(open_link(
                ElementId::from(SharedString::from(format!("{key}-site"))),
                site_url,
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.secondary)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(name),
            ))
    });
    let title_row = title.map(|title| {
        open_link(
            ElementId::from(SharedString::from(format!("{key}-title"))),
            embed.url.clone(),
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(text_colors.primary)
                .child(title),
        )
    });
    let description_row = description.map(|description| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(text_colors.secondary)
            .overflow_hidden()
            .text_ellipsis()
            .line_clamp(DESCRIPTION_LINE_CLAMP)
            .child(description)
    });
    let image_row = image.map(|image| {
        open_link(
            ElementId::from(SharedString::from(format!("{key}-image"))),
            embed.url.clone(),
            img(image)
                .w_full()
                .max_h(px(CARD_IMAGE_MAX_HEIGHT))
                .mt(theme_spacing(CARD_IMAGE_MARGIN_TOP))
                .rounded(px(CARD_IMAGE_RADIUS))
                .object_fit(ObjectFit::Cover),
        )
    });
    let footer_row = footer.map(|text| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .children(
                embed
                    .footer
                    .as_ref()
                    .and_then(|footer| footer.icon_url.clone())
                    .map(|icon| {
                        img(icon)
                            .flex_none()
                            .size(px(CARD_ICON_SIZE))
                            .rounded_full()
                    }),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.muted)
                    .child(text),
            )
    });

    Some(
        paper(paper::default_props(), cx)
            .relative()
            .flex_col()
            .map(|card| {
                if compact {
                    card.w_full()
                } else {
                    card.w(px(CARD_WIDTH))
                }
            })
            .max_w(relative(1.0))
            .rounded(px(CARD_RADIUS))
            .p(theme_spacing(2.0))
            .pl(theme_spacing(2.0) + px(CARD_ACCENT_WIDTH - CARD_BORDER_WIDTH))
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(CARD_ACCENT_WIDTH))
                    .rounded_l(px(CARD_RADIUS))
                    .bg(accent),
            )
            .children(site_row)
            .children(title_row)
            .children(description_row)
            .children(image_row)
            .children(footer_row)
            .into_any_element(),
    )
}

struct WebPlayer {
    element: AnyElement,
    radius: f32,
}

enum PlayerWidth {
    Fixed(f32),
    Fill { max: f32 },
    Full,
}

fn embed_url(provider: Option<&serde_json::Value>) -> Option<String> {
    provider?
        .get("embedUrl")?
        .as_str()
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
}

fn web_player(embed: &MessageEmbed, props: &EmbedProps, cx: &App) -> Option<WebPlayer> {
    let active = !embed.spoiler || props.revealed;
    if let Some(url) = embed_url(embed.spotify.as_ref()) {
        return Some(WebPlayer {
            element: web_player_frame(
                format!("{}-spotify", props.key),
                url,
                if props.compact {
                    PlayerWidth::Full
                } else {
                    PlayerWidth::Fixed(SPOTIFY_WIDTH)
                },
                Some(SPOTIFY_HEIGHT),
                SPOTIFY_RADIUS,
                None,
                active,
            ),
            radius: SPOTIFY_RADIUS,
        });
    }
    if let Some(url) = embed_url(embed.youtube.as_ref()) {
        let border = embed
            .color
            .as_deref()
            .and_then(parse_color)
            .unwrap_or(cx.theme().colors.primary);
        return Some(WebPlayer {
            element: web_player_frame(
                format!("{}-youtube", props.key),
                url,
                if props.compact {
                    PlayerWidth::Full
                } else {
                    PlayerWidth::Fixed(YOUTUBE_WIDTH)
                },
                (!props.compact).then_some(YOUTUBE_HEIGHT),
                YOUTUBE_RADIUS,
                Some(border),
                active,
            ),
            radius: YOUTUBE_RADIUS,
        });
    }
    let apple = embed.apple.as_ref()?;
    let apple_type = apple.get("type").and_then(|value| value.as_str())?;
    if !matches!(apple_type, "song" | "playlist" | "album") {
        return None;
    }
    let base_url = embed_url(Some(apple))?;
    let url = if cx.theme().kind == mutualzz_ui_core::ThemeKind::Dark {
        format!("{base_url}?theme=dark")
    } else {
        base_url
    };
    Some(WebPlayer {
        element: web_player_frame(
            format!("{}-apple", props.key),
            url,
            if props.compact {
                PlayerWidth::Full
            } else {
                PlayerWidth::Fill {
                    max: APPLE_MAX_WIDTH,
                }
            },
            Some(if apple_type == "song" {
                APPLE_SONG_HEIGHT
            } else {
                APPLE_COLLECTION_HEIGHT
            }),
            APPLE_RADIUS,
            None,
            active,
        ),
        radius: APPLE_RADIUS,
    })
}

fn web_player_frame(
    key: String,
    url: String,
    width: PlayerWidth,
    height: Option<f32>,
    radius: f32,
    border: Option<gpui::Hsla>,
    active: bool,
) -> AnyElement {
    let inner_radius = if border.is_some() {
        radius - YOUTUBE_BORDER
    } else {
        radius
    };
    div()
        .flex_none()
        .map(|frame| match width {
            PlayerWidth::Fixed(width) => frame.w(px(width)).max_w(relative(1.0)),
            PlayerWidth::Fill { max } => frame.w_full().max_w(px(max)),
            PlayerWidth::Full => frame.w_full().max_w(relative(1.0)),
        })
        .map(|frame| match height {
            Some(height) => frame.h(px(height)),
            None => frame.aspect_ratio(COMPACT_YOUTUBE_ASPECT_RATIO),
        })
        .rounded(px(radius))
        .when_some(border, |frame, color| {
            frame.border(px(YOUTUBE_BORDER)).border_color(color)
        })
        .child(
            canvas(
                |bounds, window, _cx| web_embed_store::prepaint(bounds, window),
                move |bounds, hitbox, window, cx| {
                    if !active {
                        return;
                    }
                    web_embed_store::place(
                        &key,
                        &url,
                        WebEmbedPlacement {
                            bounds,
                            clip: window.content_mask().bounds,
                            radius: inner_radius,
                        },
                        &hitbox,
                        window,
                        cx,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn gif_source(embed: &MessageEmbed) -> Option<String> {
    let media = embed
        .media
        .clone()
        .or_else(|| embed.image.clone())
        .or_else(|| embed.url.clone())
        .filter(|url| !url.is_empty())?;
    if !is_video_url(&media) {
        return Some(embed.image.clone().unwrap_or(media));
    }
    embed
        .image
        .clone()
        .filter(|image| !image.is_empty() && !is_video_url(image))
}

fn overlay_button(id: String) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(FAVORITE_BUTTON_SIZE))
        .rounded(px(FAVORITE_BUTTON_RADIUS))
        .bg(hsla(0.0, 0.0, 0.0, FAVORITE_BACKGROUND_ALPHA))
        .hover(|style| style.bg(hsla(0.0, 0.0, 0.0, FAVORITE_HOVER_BACKGROUND_ALPHA)))
        .cursor_pointer()
}

fn gif_embed(
    embed: &MessageEmbed,
    props: &EmbedProps,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let source = gif_source(embed)?;
    let resource = Resource::Uri(SharedUri::from(source.clone()));
    let loaded = window
        .use_asset::<ImgResourceLoader>(&resource, cx)
        .and_then(Result::ok);
    let natural = loaded.as_ref().map(|image| {
        let frame_size = image.size(0);
        (frame_size.width.0 as f32, frame_size.height.0 as f32)
    });
    let (max_width, max_height) = if props.compact {
        (COMMENT_GIF_MAX_WIDTH, COMMENT_GIF_MAX_HEIGHT)
    } else {
        (GIF_MAX_WIDTH, GIF_MAX_HEIGHT)
    };
    let (width, height) = contained_size(natural, max_width, max_height);

    let hover_id = SharedString::from(format!("{}-gif-hover", props.key));
    let hover_state = window.use_keyed_state(hover_id.clone(), cx, |_window, _cx| false);
    let hovered = *hover_state.read(cx);
    let animate = props.autoplay || hovered;

    let gif_url = embed.url.clone().unwrap_or_default();
    let favorited = !gif_url.is_empty()
        && props
            .favorite_gifs
            .iter()
            .any(|favorite| favorite.starts_with(&gif_url));
    let favorite_entry = match embed.image.as_deref().or(embed.media.as_deref()) {
        Some(preview) if !preview.is_empty() => format!("{gif_url}|{preview}"),
        _ => gif_url.clone(),
    };

    let media: AnyElement = match (animate, loaded) {
        (false, Some(still)) => canvas(
            move |_bounds, _window, _cx| {},
            move |bounds: Bounds<gpui::Pixels>, _state, window, _cx| {
                let _ = window.paint_image(
                    bounds,
                    bounds,
                    Corners::all(px(GIF_RADIUS)),
                    still.clone(),
                    0,
                    false,
                );
            },
        )
        .size_full()
        .into_any_element(),
        _ => img(source)
            .size_full()
            .rounded(px(GIF_RADIUS))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    };

    let warning = cx.theme().colors.warning;
    let white = cx.theme().colors.common.white;
    let favorite_button = (!gif_url.is_empty()).then(|| {
        let on_toggle = props.on_toggle_favorite.clone();
        Tooltip::new(
            SharedString::from(format!("{}-gif-favorite-tooltip", props.key)),
            crate::components::tooltip::props(if favorited {
                t("chat:favorites.remove")
            } else {
                t("chat:favorites.add")
            }),
        )
        .child(
            overlay_button(format!("{}-gif-favorite", props.key))
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_toggle(favorite_entry.clone(), window, cx);
                })
                .child(
                    Icon::new(IconName::Star)
                        .weight(if favorited {
                            Weight::Fill
                        } else {
                            Weight::Regular
                        })
                        .size(px(FAVORITE_ICON_SIZE))
                        .color(if favorited { warning } else { white }),
                ),
        )
    });

    let download_button = embed.original.as_ref().map(|original| {
        let url = original.url.clone();
        Tooltip::new(
            SharedString::from(format!("{}-gif-download-tooltip", props.key)),
            crate::components::tooltip::props(t("common:media.download")),
        )
        .child(
            overlay_button(format!("{}-gif-download", props.key))
                .on_click(move |_event, _window, cx| {
                    cx.stop_propagation();
                    cx.open_url(&url);
                })
                .child(
                    Icon::new(IconName::DownloadSimple)
                        .size(px(FAVORITE_ICON_SIZE))
                        .color(white),
                ),
        )
    });

    let page_url = embed.url.clone();
    Some(
        div()
            .id(SharedString::from(format!("{}-gif", props.key)))
            .relative()
            .flex()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .max_w(relative(1.0))
            .on_hover(move |is_hovered, _window, cx| {
                let is_hovered = *is_hovered;
                hover_state.update(cx, |hovered, cx| {
                    *hovered = is_hovered;
                    cx.notify();
                });
            })
            .when_some(page_url, |frame, url| {
                frame
                    .cursor_pointer()
                    .on_click(move |_event, _window, cx| cx.open_url(&url))
            })
            .child(media)
            .when_some(download_button, |frame, button| {
                frame.child(
                    div()
                        .id("gif-download-slot")
                        .absolute()
                        .top(theme_spacing(FAVORITE_BUTTON_OFFSET))
                        .right(theme_spacing(DOWNLOAD_BUTTON_OFFSET) + px(FAVORITE_BUTTON_SIZE))
                        .transition_properties(
                            &[gpui::TransitionProperty::Opacity],
                            std::time::Duration::from_millis(150),
                            gpui::css_ease,
                        )
                        .when(!hovered, |slot| slot.opacity(0.0))
                        .child(button),
                )
            })
            .when_some(favorite_button, |frame, button| {
                frame.child(
                    div()
                        .absolute()
                        .top(theme_spacing(FAVORITE_BUTTON_OFFSET))
                        .right(theme_spacing(FAVORITE_BUTTON_OFFSET))
                        .id("gif-favorite-slot")
                        .transition_properties(
                            &[gpui::TransitionProperty::Opacity],
                            std::time::Duration::from_millis(150),
                            gpui::css_ease,
                        )
                        .when(!favorited && !hovered, |slot| slot.opacity(0.0))
                        .child(button),
                )
            })
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_drops_www_and_ports() {
        assert_eq!(
            hostname_of("https://www.example.com:8080/a?b").as_deref(),
            Some("example.com")
        );
        assert_eq!(hostname_of("not a url"), None);
    }

    #[test]
    fn video_urls_are_detected_like_electron() {
        assert!(is_video_url("https://x.com/a.MP4?x=1"));
        assert!(is_video_url("https://x.com/a.webm"));
        assert!(!is_video_url("https://x.com/a.gif"));
    }

    #[test]
    fn gif_size_is_contained_and_never_upscaled() {
        assert_eq!(contained_size(None, 400.0, 300.0), (160.0, 120.0));
        assert_eq!(
            contained_size(Some((800.0, 300.0)), 400.0, 300.0),
            (400.0, 150.0)
        );
        assert_eq!(
            contained_size(Some((100.0, 50.0)), 400.0, 300.0),
            (100.0, 50.0)
        );
    }
}
