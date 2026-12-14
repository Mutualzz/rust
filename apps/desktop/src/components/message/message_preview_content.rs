use mutualzz_i18n::t;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{AnyElement, App, ObjectFit, Window, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::parse_markdown;
use mutualzz_protocol::{CodedLink, EXPRESSION_TYPE_STICKER, Message, Role, User};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::message::message_attachment::{AttachmentHandlers, message_attachment};
use crate::components::message::message_embed::{EmbedProps, FavoriteToggle, message_embed};
use crate::components::post::post_embed_preview::{PostPreviewProps, post_embed_preview};
use crate::components::space::coded_link_preview::{CodedLinkProps, coded_link_preview};
use crate::stores::account_settings_store;

const STICKER_SIZE: f32 = 160.0;

pub type RevealHandler = Rc<dyn Fn(String, &mut App)>;
pub type CodedLinkPropsFactory = Rc<dyn Fn(&CodedLink, &App) -> CodedLinkProps>;
pub type OpenPostHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct PreviewHandlers {
    pub attachments: AttachmentHandlers,
    pub revealed: HashSet<String>,
    pub on_reveal: RevealHandler,
    pub on_toggle_favorite: FavoriteToggle,
    pub coded_link_props: CodedLinkPropsFactory,
    pub on_open_post: OpenPostHandler,
    pub users: HashMap<String, User>,
    pub roles: Vec<Role>,
}

pub fn message_preview_content(
    key_prefix: &str,
    message: &Message,
    handlers: &PreviewHandlers,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let preferences = account_settings_store::messages(cx).clone();
    let text_colors = cx.theme().typography.colors;
    let stickers: Vec<_> = message
        .expressions
        .iter()
        .flatten()
        .filter(|expression| expression.expression_type == EXPRESSION_TYPE_STICKER)
        .collect();
    let coded_links = message.coded_links.as_deref().unwrap_or_default();
    let hide_invite_url = mutualzz_client::links::should_hide_invite_url_content(
        message.content.as_deref(),
        coded_links.len(),
    );
    let content = message
        .content
        .as_deref()
        .filter(|content| !content.is_empty() && !hide_invite_url);
    let embeds = message
        .embeds
        .as_deref()
        .filter(|_| preferences.show_link_embeds)
        .unwrap_or_default();
    let has_content = content.is_some()
        || !stickers.is_empty()
        || !message.attachments.is_empty()
        || !embeds.is_empty()
        || !coded_links.is_empty();
    let reveal_all = preferences.reveal_all_spoilers;

    let sticker_row = (!stickers.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .children(stickers.iter().map(|sticker| {
                img(rest.expression_url(sticker))
                    .size(px(STICKER_SIZE))
                    .object_fit(ObjectFit::Contain)
            }))
    });
    let markdown = content.map(|content| {
        let blocks = parse_markdown(content);
        markdown_renderer(
            &blocks,
            MarkdownContext {
                line_clamp: None,
                line_height: None,
                key: &format!("{key_prefix}-markdown"),
                rest,
                users: &handlers.users,
                member_names: None,
                member_cosmetics: None,
                roles: &handlers.roles,
                text_color: text_colors.primary,
                font_weight: None,
                level: None,
                emoji_only: false,
                font_scale: preferences.chat_font_scale,
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
            },
            window,
            cx,
        )
    });
    let in_nsfw_channel =
        crate::stores::client_state_store::channel_is_nsfw(&message.channel_id, cx);
    let attachments: Vec<AnyElement> = message
        .attachments
        .iter()
        .map(|attachment| {
            message_attachment(
                attachment,
                reveal_all || handlers.revealed.contains(&attachment.id),
                attachment.is_nsfw() && !in_nsfw_channel,
                handlers.attachments.clone(),
                window,
                cx,
            )
        })
        .collect();
    let embed_elements: Vec<AnyElement> = embeds
        .iter()
        .enumerate()
        .filter_map(|(index, embed)| {
            let key = format!("{key_prefix}-embed-{index}");
            if let (true, Some(post)) = (embed.embed_type == "post", embed.post.as_ref()) {
                let post_id = post.id.clone();
                let on_open_post = handlers.on_open_post.clone();
                return Some(post_embed_preview(
                    post,
                    PostPreviewProps {
                        key,
                        rest,
                        on_open: Rc::new(move |window, cx| {
                            on_open_post(post_id.clone(), window, cx)
                        }),
                        compact: true,
                    },
                    window,
                    cx,
                ));
            }
            let reveal_key = key.clone();
            let on_reveal = handlers.on_reveal.clone();
            message_embed(
                embed,
                EmbedProps {
                    revealed: reveal_all || handlers.revealed.contains(&key),
                    key,
                    on_reveal: Rc::new(move |_window, cx| on_reveal(reveal_key.clone(), cx)),
                    autoplay: preferences.gif_autoplay,
                    favorite_gifs: &preferences.favorite_gifs,
                    on_toggle_favorite: handlers.on_toggle_favorite.clone(),
                    compact: true,
                    nsfw_blur: embed.nsfw == Some(true) && !in_nsfw_channel,
                },
                window,
                cx,
            )
        })
        .collect();
    let link_elements: Vec<AnyElement> = coded_links
        .iter()
        .map(|link| {
            let props = (handlers.coded_link_props)(link, cx);
            coded_link_preview(link, rest, props, window, cx)
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .min_w_0()
        .max_w_full()
        .overflow_hidden()
        .children(sticker_row)
        .children(markdown)
        .when(!attachments.is_empty(), |body| {
            body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .max_w_full()
                    .children(attachments),
            )
        })
        .when(!embed_elements.is_empty(), |body| {
            body.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.75))
                    .max_w_full()
                    .children(embed_elements),
            )
        })
        .when(!link_elements.is_empty(), |body| {
            body.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.75))
                    .children(link_elements),
            )
        })
        .when(!has_content, |body| {
            body.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_colors.muted)
                    .child(t("chat:search.noText")),
            )
        })
        .into_any_element()
}
