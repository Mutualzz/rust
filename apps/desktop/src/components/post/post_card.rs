use mutualzz_i18n::t;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, FontWeight, MouseButton, ObjectFit, Pixels, Point, SharedString, Stateful,
    TransitionProperty, Window, css_ease, div, img, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_client::posts::Post;
use mutualzz_protocol::EXPRESSION_TYPE_STICKER;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, PaperProps, QUICK_TRANSITION, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::components::markdown::link_pill::hashtag_pill;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::message::message_attachment::{AttachmentHandlers, message_attachment};
use crate::components::message::message_embed::{EmbedProps, FavoriteToggle, message_embed};
use crate::components::paper::{self, paper};
use crate::components::post::post_actions::PostActions;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};
use crate::components::views::text_channel_view::message::{full_timestamp, header_time};
use crate::stores::{account_settings_store, post_store};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const AVATAR_SIZE: f32 = 36.0;
const STICKER_SIZE: u32 = 64;
const TOOLBAR_RADIUS: f32 = 8.0;
const TOOLBAR_ELEVATION: i8 = 2;
const TOOLBAR_ELEVATION_EMBOSSED: i8 = 4;
const TOOLBAR_FADE: Duration = Duration::from_millis(150);
const PILL_HEIGHT: f32 = 28.0;
const PILL_RADIUS: f32 = 8.0;
const PILL_PADDING_X: f32 = 2.0;
const PILL_GAP: f32 = 1.5;
const PILL_ICON_SIZE: f32 = 16.0;
const PILL_BORDER_ALPHA: u8 = 24;
const PILL_ACTIVE_ALPHA: u8 = 18;
const PILL_ACTIVE_HOVER_ALPHA: u8 = 28;
const PILL_SURFACE_ALPHA: u8 = 80;
const PILL_HOVER_ALPHA: u8 = 12;
const PILL_TRANSITION: Duration = Duration::from_millis(120);

pub type PostAction = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type PostMenuAction = Rc<dyn Fn(String, Point<Pixels>, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct PostHandlers {
    pub open_comments: PostAction,
    pub open_context_menu: PostMenuAction,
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

fn card_group(post: &Post) -> SharedString {
    SharedString::from(format!("post-card-{}", post.id))
}

pub fn card_paper(props: &PostCardProps, cx: &App) -> Stateful<mutualzz_ui::Surface> {
    let group = card_group(props.post);
    let open_menu = props.handlers.open_context_menu.clone();
    let post_id = props.post.id.clone();
    paper(
        PaperProps {
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .overflow_hidden()
    .rounded(px(CARD_RADIUS))
    .id(group.clone())
    .group(group)
    .transition_properties(
        &[TransitionProperty::Background],
        QUICK_TRANSITION,
        css_ease,
    )
    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
        open_menu(post_id.clone(), event.position, window, cx);
    })
}

fn toolbar_button(
    id: String,
    label: String,
    icon: IconName,
    danger: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let mut props = IconButtonProps {
        size: SizeValue::Size(Size::Sm),
        variant: Variant::Plain,
        ..icon_button::default_props(cx)
    };
    if danger {
        props.color = Color::Danger.into();
    }
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(label.clone()),
    )
    .child(
        IconButton::new(SharedString::from(id), Icon::new(icon), props)
            .aria_label(label)
            .on_click(move |_event, window, cx| on_click(window, cx)),
    )
    .into_any_element()
}

fn post_toolbar(props: &PostCardProps, cx: &App) -> AnyElement {
    let post = props.post;
    let actions = PostActions::new(
        post,
        props.account_id,
        crate::stores::client_state_store::nsfw_enabled(cx),
        props.rest,
        props.handlers.report.clone(),
    );
    let surface = cx.theme().colors.surface.solid();
    let link_actions = actions.clone();
    let copy_link = toolbar_button(
        format!("post-copy-link-{}", post.id),
        t("chat:contextMenu.copyLink"),
        IconName::Link,
        false,
        move |_window, cx| link_actions.copy_link(cx),
        cx,
    );
    let delete = actions.can_delete.then(|| {
        let delete_actions = actions.clone();
        toolbar_button(
            format!("post-delete-{}", post.id),
            t("chat:feed.actions.deletePost"),
            IconName::Trash,
            true,
            move |window, cx| delete_actions.confirm_delete(window, cx),
            cx,
        )
    });
    let report = actions.can_report.then(|| {
        let report_actions = actions.clone();
        toolbar_button(
            format!("post-report-{}", post.id),
            t("chat:feed.actions.reportPost"),
            IconName::Flag,
            true,
            move |window, cx| report_actions.report(window, cx),
            cx,
        )
    });
    paper(
        PaperProps {
            elevation: paper::embossed(TOOLBAR_ELEVATION_EMBOSSED, TOOLBAR_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .flex_none()
    .items_center()
    .gap(theme_spacing(0.25))
    .p(theme_spacing(0.5))
    .rounded(px(TOOLBAR_RADIUS))
    .bg(surface)
    .id(SharedString::from(format!("post-toolbar-{}", post.id)))
    .transition_properties(&[TransitionProperty::Opacity], TOOLBAR_FADE, css_ease)
    .opacity(0.0)
    .group_hover(card_group(post), |style| style.opacity(1.0))
    .child(copy_link)
    .children(delete)
    .children(report)
    .into_any_element()
}

pub fn post_feed_header(props: &PostCardProps, cx: &App) -> AnyElement {
    let post = props.post;
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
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
                        member_cosmetics: None,
                        member_avatar: None,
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
        .child(post_toolbar(props, cx))
        .into_any_element()
}

struct ActionPill {
    id: SharedString,
    label: String,
    icon: IconName,
    count: Option<u32>,
    active: bool,
}

fn action_pill(
    pill: ActionPill,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let neutral = theme.colors.neutral;
    let surface = theme.colors.surface.solid();
    let text_color = if pill.active {
        primary
    } else {
        theme.typography.colors.primary
    };
    let (border, background, hover_background) = if pill.active {
        (
            primary,
            with_alpha(primary, PILL_ACTIVE_ALPHA),
            with_alpha(primary, PILL_ACTIVE_HOVER_ALPHA),
        )
    } else {
        (
            with_alpha(neutral, PILL_BORDER_ALPHA),
            with_alpha(surface, PILL_SURFACE_ALPHA),
            with_alpha(neutral, PILL_HOVER_ALPHA),
        )
    };
    let weight = if pill.active {
        Weight::Fill
    } else {
        Weight::Regular
    };
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{}-tooltip", pill.id)),
        crate::components::tooltip::props(pill.label.clone()),
    )
    .child(
        div()
            .id(pill.id)
            .role(gpui::accesskit::Role::Button)
            .aria_label(pill.label)
            .aria_toggled(if pill.active {
                gpui::accesskit::Toggled::True
            } else {
                gpui::accesskit::Toggled::False
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(PILL_GAP))
            .h(px(PILL_HEIGHT))
            .px(theme_spacing(PILL_PADDING_X))
            .rounded(px(PILL_RADIUS))
            .border_1()
            .border_color(border)
            .bg(background)
            .text_color(text_color)
            .cursor_pointer()
            .transition_properties(
                &[
                    TransitionProperty::Background,
                    TransitionProperty::BorderColor,
                ],
                PILL_TRANSITION,
                css_ease,
            )
            .hover(move |style| style.bg(hover_background))
            .on_click(move |_event, window, cx| on_click(window, cx))
            .child(
                Icon::new(pill.icon)
                    .weight(weight)
                    .size(px(PILL_ICON_SIZE))
                    .text_color(text_color),
            )
            .children(pill.count.map(|count| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .line_height(relative(1.0))
                    .child(count.to_string())
            })),
    )
    .into_any_element()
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
        .gap(theme_spacing(1.25))
        .child(action_pill(
            ActionPill {
                id: SharedString::from(format!("post-like-{}", post.id)),
                label: if post.liked {
                    t("chat:feed.actions.unlike")
                } else {
                    t("chat:feed.actions.like")
                },
                icon: IconName::Heart,
                count: Some(post.like_count),
                active: post.liked,
            },
            move |_window, cx| {
                post_store::toggle(&like_id, post_store::PostToggle::Like, &like_rest, cx)
            },
            cx,
        ))
        .child(action_pill(
            ActionPill {
                id: SharedString::from(format!("post-comments-{}", post.id)),
                label: t("chat:feed.comments.title"),
                icon: IconName::ChatCircle,
                count: Some(post.comment_count),
                active: props.comments_active,
            },
            move |window, cx| (comment_handlers.open_comments)(comment_id.clone(), window, cx),
            cx,
        ))
        .child(action_pill(
            ActionPill {
                id: SharedString::from(format!("post-share-{}", post.id)),
                label: t("chat:feed.share.title"),
                icon: IconName::Repeat,
                count: Some(post.share_count),
                active: post.shared,
            },
            move |window, cx| (share_handlers.share)(share_id.clone(), window, cx),
            cx,
        ))
        .child(action_pill(
            ActionPill {
                id: SharedString::from(format!("post-save-{}", post.id)),
                label: if post.saved {
                    t("chat:feed.actions.unsavePost")
                } else {
                    t("chat:feed.actions.savePost")
                },
                icon: IconName::BookmarkSimple,
                count: None,
                active: post.saved,
            },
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
    let blocks = parse_markdown_with_role(content, MarkdownRole::Profile);
    let users = HashMap::new();
    let text_color = cx.theme().typography.colors.primary;
    markdown_renderer(
        &blocks,
        MarkdownContext {
            key,
            rest,
            users: &users,
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color,
            font_weight: None,
            level,
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
            line_clamp: None,
            line_height: None,
        },
        window,
        cx,
    )
}

pub fn post_hashtags(post: &Post, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    if post.hashtags.is_empty() {
        return None;
    }
    let pills: Vec<AnyElement> = post
        .hashtags
        .iter()
        .map(|hashtag| {
            hashtag_pill(
                SharedString::from(format!("post-hashtag-{}-{}", post.id, hashtag.id)),
                &hashtag.tag,
                window,
                cx,
            )
        })
        .collect();
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .children(pills)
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
                    nsfw_blur: false,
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
                post.nsfw,
                props.handlers.attachments.clone(),
                window,
                cx,
            )
        })
        .collect();
    let hashtags = post_hashtags(post, window, cx);
    card_paper(&props, cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(3.0))
                .w_full()
                .child(header)
                .children(content)
                .children(post_stickers(post, props.rest))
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
                .children(hashtags)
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
