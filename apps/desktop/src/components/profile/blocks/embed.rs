use gpui::{AnyElement, App, canvas, div, prelude::*, rgba};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::profile::embed::{embed_kind_label_key, iframe_embed_url};
use mutualzz_i18n::t_args;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_css_color};

use super::{BlockContext, BlockFrame, element_key, full_block};
use crate::stores::web_embed_store::{self, WebEmbedPlacement};

const DEFAULT_BACKGROUND: u32 = 0x00000026;
const SPOTIFY_KIND: &str = "spotify";
const PLACEHOLDER_GAP: f32 = 1.5;
const PLACEHOLDER_ICON_SIZE: f32 = 28.0;
const PLACEHOLDER_ICON_OPACITY: f32 = 0.5;

pub fn embed_block(
    kind: &str,
    url: Option<&str>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &App,
) -> Option<AnyElement> {
    embed_with_background(
        kind,
        url,
        background_color,
        rgba(DEFAULT_BACKGROUND).into(),
        frame,
        context,
        cx,
    )
}

pub fn spotify_music_block(
    url: &str,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &App,
) -> Option<AnyElement> {
    iframe_embed_url(SPOTIFY_KIND, Some(url))?;
    embed_with_background(
        SPOTIFY_KIND,
        Some(url),
        background_color,
        gpui::transparent_black(),
        frame,
        context,
        cx,
    )
}

fn embed_with_background(
    kind: &str,
    url: Option<&str>,
    background_color: Option<&str>,
    default_background: gpui::Hsla,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &App,
) -> Option<AnyElement> {
    if kind.is_empty() {
        return None;
    }
    let scale = frame.scale;
    let embed_url = iframe_embed_url(kind, url);
    let has_link = embed_url.is_some();
    let kind_label = mutualzz_i18n::t(embed_kind_label_key(kind));
    let background = background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color)
        .unwrap_or(default_background);
    let radius = frame.radius();
    let container = full_block()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(scale.spacing(PLACEHOLDER_GAP))
        .rounded(radius)
        .overflow_hidden()
        .bg(background);
    Some(
        match embed_url.filter(|_| !context.editing) {
            Some(embed_url) => {
                let key = element_key(context, "embed").to_string();
                container.child(
                    canvas(
                        |bounds, window, _cx| web_embed_store::prepaint(bounds, window),
                        move |bounds, hitbox, window, cx| {
                            web_embed_store::place(
                                &key,
                                &embed_url,
                                WebEmbedPlacement {
                                    bounds,
                                    clip: window.content_mask().bounds,
                                    radius: f32::from(radius),
                                },
                                &hitbox,
                                window,
                                cx,
                            );
                        },
                    )
                    .size_full(),
                )
            }
            None => {
                container
                    .child(div().opacity(PLACEHOLDER_ICON_OPACITY).child(
                        Icon::new(IconName::PlayCircle).size(scale.px(PLACEHOLDER_ICON_SIZE)),
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_size(scale.font_xs())
                            .text_color(cx.theme().typography.colors.muted)
                            .text_center()
                            .child(if has_link {
                                kind_label.to_owned()
                            } else {
                                t_args(
                                    "settings:profile.embed.placeholder",
                                    &[("kind", &kind_label)],
                                )
                            }),
                    )
            }
        }
        .into_any_element(),
    )
}
