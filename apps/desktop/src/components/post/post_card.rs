use mutualzz_i18n::t;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::parse_markdown;
use mutualzz_client::posts::Post;
use mutualzz_protocol::EXPRESSION_TYPE_STICKER;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::message::message_attachment::{AttachmentHandlers, message_attachment};
use crate::components::message::message_embed::{EmbedProps, FavoriteToggle, message_embed};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};
use crate::components::views::text_channel_view::message::{full_timestamp, header_time};
use crate::stores::{account_settings_store, post_store};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION_EMBOSSED: i8 = 4;
const AVATAR_SIZE: f32 = 36.0;
const STICKER_SIZE: u32 = 64;

pub type PostAction = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct PostHandlers {
    pub open_comments: PostAction,
    pub share: PostAction,
    pub report: PostAction,
    pub reveal_embed: PostAction,
    pub attachments: AttachmentHandlers,
    pub toggle_favorite_gif: FavoriteToggle,
}

pub struct PostCardProps<'a> {
    pub post: &'a Post,
    pub rest: &'a RestClient,
    pub account_id: Option<&'a str>,
    pub author_status: &'a str,
    pub revealed: &'a HashSet<String>,
    pub comments_active: bool,
    pub handlers: &'a PostHandlers,
}

pub fn card_paper(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .overflow_hidden()
    .rounded(px(CARD_RADIUS))
}

pub fn post_feed_header(props: &PostCardProps, cx: &App) -> AnyElement {
    let post = props.post;
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
    let is_own = props.account_id == Some(post.author_id.as_str());
    let action_id = post.id.clone();
    let handlers = props.handlers.clone();
    let rest = props.rest.clone();
    let action = if is_own {
        mutualzz_ui::Tooltip::new(
            SharedString::from(format!("post-delete-tooltip-{}", post.id)),
            crate::components::tooltip::props(t("chat:feed.actions.deletePost")),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("post-delete-{}", post.id)),
                Icon::new(IconName::Trash),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Danger.into(),
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, _window, cx| post_store::delete(&action_id, &rest, cx)),
        )
        .into_any_element()
    } else {
        mutualzz_ui::Tooltip::new(
            SharedString::from(format!("post-report-tooltip-{}", post.id)),
            crate::components::tooltip::props(t("chat:feed.actions.reportPost")),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("post-report-{}", post.id)),
                Icon::new(IconName::Flag),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Danger.into(),
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, window, cx| (handlers.report)(action_id.clone(), window, cx)),
        )
        .into_any_element()
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .min_w_0()
                .child(user_avatar_with_badge(
                    post.author.as_ref(),
                    props.rest,
                    AVATAR_SIZE,
                    false,
                    AvatarBadge {
                        status: props.author_status,
                        cut_color: surface,
                        show_offline: false,
                    },
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::SEMIBOLD)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(
                                    post.author
                                        .as_ref()
                                        .map(|author| author.display_name().to_owned())
                                        .unwrap_or_else(|| t("chat:unknownUser").to_owned()),
                                ),
                        )
                        .child(
                            mutualzz_ui::Tooltip::new(
                                SharedString::from(format!("post-time-{}", post.id)),
                                crate::components::tooltip::props(full_timestamp(&post.created_at)),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(theme.typography.colors.secondary)
                                    .child(header_time(&post.created_at)),
                            ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(copy_link_button(&post.id, cx))
                .child(action),
        )
        .into_any_element()
}

fn copy_link_button(post_id: &str, cx: &App) -> AnyElement {
    let url = mutualzz_client::app_url::build_post_url(post_id);
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("post-copy-link-tooltip-{post_id}")),
        crate::components::tooltip::props(t("chat:contextMenu.copyLink")),
    )
    .child(
        IconButton::new(
            SharedString::from(format!("post-copy-link-{post_id}")),
            Icon::new(IconName::Link),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("chat:contextMenu.copyLink"))
        .on_click(move |_event, _window, cx| crate::components::copy_link::copy_link(&url, cx)),
    )
    .into_any_element()
}

fn feed_action(
    id: SharedString,
    icon: Icon,
    count: Option<u32>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .child(
            IconButton::new(
                id,
                icon,
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .children(count.map(|count| {
            div()
                .typography(TypographyLevel::BodySm)
                .child(count.to_string())
        }))
        .into_any_element()
}

fn weight(active: bool) -> Weight {
    if active {
        Weight::Fill
    } else {
        Weight::Regular
    }
}

pub fn post_feed_actions(props: &PostCardProps, cx: &App) -> AnyElement {
    let post = props.post;
    let like_id = post.id.clone();
    let like_rest = props.rest.clone();
    let save_id = post.id.clone();
    let save_rest = props.rest.clone();
    let comment_id = post.id.clone();
    let comment_handlers = props.handlers.clone();
    let share_id = post.id.clone();
    let share_handlers = props.handlers.clone();
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(theme_spacing(4.0))
        .child(feed_action(
            SharedString::from(format!("post-like-{}", post.id)),
            Icon::new(IconName::Heart).weight(weight(post.liked)),
            Some(post.like_count),
            move |_window, cx| {
                post_store::toggle(&like_id, post_store::PostToggle::Like, &like_rest, cx)
            },
            cx,
        ))
        .child(feed_action(
            SharedString::from(format!("post-comments-{}", post.id)),
            Icon::new(IconName::ChatCircle).weight(weight(props.comments_active)),
            Some(post.comment_count),
            move |window, cx| (comment_handlers.open_comments)(comment_id.clone(), window, cx),
            cx,
        ))
        .child(feed_action(
            SharedString::from(format!("post-share-{}", post.id)),
            Icon::new(IconName::Repeat).weight(weight(post.shared)),
            Some(post.share_count),
            move |window, cx| (share_handlers.share)(share_id.clone(), window, cx),
            cx,
        ))
        .child(feed_action(
            SharedString::from(format!("post-save-{}", post.id)),
            Icon::new(IconName::BookmarkSimple).weight(weight(post.saved)),
            None,
            move |_window, cx| {
                post_store::toggle(&save_id, post_store::PostToggle::Save, &save_rest, cx)
            },
            cx,
        ))
        .into_any_element()
}

pub fn post_stickers(post: &Post, rest: &RestClient) -> Option<AnyElement> {
    let stickers: Vec<_> = post
        .expressions
        .iter()
        .filter(|expression| expression.expression_type == EXPRESSION_TYPE_STICKER)
        .collect();
    if stickers.is_empty() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .children(stickers.into_iter().map(|sticker| {
                img(rest.sticker_url(sticker, STICKER_SIZE))
                    .size(px(STICKER_SIZE as f32))
                    .object_fit(ObjectFit::Contain)
            }))
            .into_any_element(),
    )
}

pub fn post_markdown(
    post: &Post,
    rest: &RestClient,
    level: Option<TypographyLevel>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let content = post
        .content
        .as_deref()
        .filter(|content| !content.is_empty())?;
    Some(markdown_content(
        &format!("post-content-{}", post.id),
        content,
        rest,
        level,
        window,
        cx,
    ))
}

pub fn markdown_content(
    key: &str,
    content: &str,
    rest: &RestClient,
    level: Option<TypographyLevel>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let blocks = parse_markdown(content);
    let users = HashMap::new();
    let text_color = cx.theme().typography.colors.primary;
    markdown_renderer(
        &blocks,
        MarkdownContext {
            key,
            rest,
            users: &users,
            member_names: None,
            roles: &[],
            text_color,
            level,
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            line_clamp: None,
            line_height: None,
        },
        window,
        cx,
    )
}

pub fn post_hashtags(post: &Post, cx: &App) -> Option<AnyElement> {
    if post.hashtags.is_empty() {
        return None;
    }
    let info = cx.theme().colors.info;
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.5))
            .children(post.hashtags.iter().map(|hashtag| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(info)
                    .child(format!("#{}", hashtag.tag))
            }))
            .into_any_element(),
    )
}

fn is_only_gif_url(post: &Post) -> bool {
    let has_gif_embed = post.embeds.iter().any(|embed| embed.embed_type == "gifv");
    let Some(content) = post.content.as_deref().map(str::trim) else {
        return false;
    };
    has_gif_embed && !content.contains(' ') && is_gif_url(content)
}

pub fn is_gif_url(value: &str) -> bool {
    let lowered = value.to_lowercase();
    let Some(rest) = lowered
        .strip_prefix("https://")
        .or_else(|| lowered.strip_prefix("http://"))
    else {
        return false;
    };
    let hosts = [
        "klipy.com/gifs/",
        "tenor.com/",
        "c.tenor.com/",
        "media.tenor.com/",
        "giphy.com/",
        "media.giphy.com/",
        "i.giphy.com/",
        "imgur.com/",
        "i.imgur.com/",
        "redgifs.com/",
    ];
    if hosts.iter().any(|host| rest.starts_with(host)) {
        return true;
    }
    let path = rest.split('?').next().unwrap_or_default();
    path.ends_with(".gif")
}

pub fn post_card(props: PostCardProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let post = props.post;
    let preferences = account_settings_store::messages(cx).clone();
    let header = post_feed_header(&props, cx);
    let actions = post_feed_actions(&props, cx);
    let content = (!is_only_gif_url(post))
        .then(|| post_markdown(post, props.rest, None, window, cx))
        .flatten();
    let embeds: Vec<AnyElement> = post
        .embeds
        .iter()
        .enumerate()
        .filter_map(|(index, embed)| {
            let key = format!("post-embed-{}-{index}", post.id);
            let reveal_key = key.clone();
            let reveal = props.handlers.reveal_embed.clone();
            message_embed(
                embed,
                EmbedProps {
                    revealed: preferences.reveal_all_spoilers || props.revealed.contains(&key),
                    key,
                    on_reveal: Rc::new(move |window, cx| reveal(reveal_key.clone(), window, cx)),
                    autoplay: preferences.gif_autoplay,
                    favorite_gifs: &preferences.favorite_gifs,
                    on_toggle_favorite: props.handlers.toggle_favorite_gif.clone(),
                    compact: false,
                },
                window,
                cx,
            )
        })
        .collect();
    let attachments: Vec<AnyElement> = post
        .attachments
        .iter()
        .map(|attachment| {
            message_attachment(
                attachment,
                preferences.reveal_all_spoilers || props.revealed.contains(&attachment.id),
                props.handlers.attachments.clone(),
                window,
                cx,
            )
        })
        .collect();
    card_paper(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(3.0))
                .w_full()
                .child(header)
                .children(post_stickers(post, props.rest))
                .children(content)
                .when(!embeds.is_empty(), |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .children(embeds),
                    )
                })
                .when(!attachments.is_empty(), |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme_spacing(1.5))
                            .children(attachments),
                    )
                })
                .children(post_hashtags(post, cx))
                .child(actions),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_urls_match_the_electron_pattern() {
        assert!(is_gif_url("https://tenor.com/view/cat-123"));
        assert!(is_gif_url("https://example.com/funny.gif?x=1"));
        assert!(!is_gif_url("https://example.com/page"));
        assert!(!is_gif_url("tenor.com/view/cat"));
    }
}
