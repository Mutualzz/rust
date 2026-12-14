use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, Pixels, Point, SharedString, Window, div, img,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::forums::{
    forum_emoji_to_reaction, forum_post_reply_count, forum_post_thumbnail,
};
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_client::{ClientState, RestClient, reaction_emojis_match, snowflake_timestamp_ms};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{Channel, Forum, ForumLayout, Message};
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing, with_alpha,
};

use crate::components::forum::forum_tags::forum_applied_tags;
use crate::components::message::message_reaction_emoji::message_reaction_emoji;
use crate::components::message::message_reactions::{
    ReactionPillContext, ReactionToggleHandler, message_reaction_pill,
};
use crate::components::paper::{self, paper};
use crate::components::thread::{KeyboardFocus, focus_ring};

const THUMBNAIL_SIZE: f32 = 80.0;
const GALLERY_IMAGE_HEIGHT: f32 = 168.0;
const CARD_RADIUS: f32 = 8.0;
const THUMBNAIL_RADIUS: f32 = 8.0;
const CARD_HOVER_ALPHA: u8 = 10;
const CARD_TRANSITION: Duration = Duration::from_millis(120);
const PIN_ICON_SIZE: f32 = 16.0;
const LOCK_ICON_SIZE: f32 = 14.0;
const FOOTER_ICON_SIZE: f32 = 16.0;
const GALLERY_PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const MUTED_ICON_OPACITY: f32 = 0.7;
const PLACEHOLDER_OPACITY: f32 = 0.35;
const EMPTY_REACTION_HEIGHT: f32 = 28.0;
const EMPTY_REACTION_RADIUS: f32 = 8.0;
const EMPTY_REACTION_BORDER_ALPHA: u8 = 24;
const EMPTY_REACTION_BACKGROUND_ALPHA: u8 = 80;
const EMPTY_REACTION_HOVER_ALPHA: u8 = 12;
const EMPTY_REACTION_EMOJI_SIZE: f32 = 18.0;

pub type CardOpenHandler = Rc<dyn Fn(&mut Window, &mut App)>;
pub type CardMenuHandler = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

pub struct ForumPostCardProps<'props> {
    pub post: &'props Channel,
    pub forum: Option<&'props Forum>,
    pub first_message: Option<&'props Message>,
    pub layout: ForumLayout,
    pub unread: bool,
    pub open: bool,
    pub preview: Option<AnyElement>,
    pub focus: KeyboardFocus,
    pub on_open: CardOpenHandler,
    pub on_context_menu: CardMenuHandler,
    pub on_toggle_reaction: ReactionToggleHandler,
}

fn default_reaction(
    post: &Channel,
    message: &Message,
    forum: &Forum,
    on_toggle: ReactionToggleHandler,
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let emoji = forum_emoji_to_reaction(
        &state.expressions,
        forum.default_reaction_emoji_id.as_deref(),
        forum.default_reaction_emoji_name.as_deref(),
    )?;
    let existing = message
        .reactions
        .iter()
        .find(|reaction| reaction_emojis_match(&reaction.emoji, &emoji));
    let content = match existing {
        Some(reaction) => message_reaction_pill(
            ReactionPillContext {
                channel_id: &post.id,
                message_id: &message.id,
                space_id: post.space_id.as_deref(),
                on_toggle,
            },
            reaction,
            rest,
            state,
            cx,
        ),
        None => {
            let colors = cx.theme().colors;
            let hover_background = with_alpha(colors.neutral, EMPTY_REACTION_HOVER_ALPHA);
            div()
                .id(SharedString::from(format!(
                    "forum-post-{}-empty-reaction",
                    post.id
                )))
                .role(gpui::accesskit::Role::Button)
                .aria_label(t_args("chat:a11y.toggleReaction", &[("value", &0)]))
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .h(px(EMPTY_REACTION_HEIGHT))
                .px(theme_spacing(2.0))
                .rounded(px(EMPTY_REACTION_RADIUS))
                .border_1()
                .border_color(with_alpha(colors.neutral, EMPTY_REACTION_BORDER_ALPHA))
                .bg(with_alpha(
                    colors.surface.solid(),
                    EMPTY_REACTION_BACKGROUND_ALPHA,
                ))
                .cursor_pointer()
                .hover(move |style| style.bg(hover_background))
                .child(message_reaction_emoji(
                    &emoji,
                    EMPTY_REACTION_EMOJI_SIZE,
                    rest,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .line_height(px(TypographyLevel::BodySm.style().font_size))
                        .child("0"),
                )
                .on_click(move |_event, window, cx| on_toggle(emoji.clone(), window, cx))
                .into_any_element()
        }
    };
    Some(
        div()
            .id(SharedString::from(format!(
                "forum-post-{}-default-reaction",
                post.id
            )))
            .on_click(|_event, _window, cx| cx.stop_propagation())
            .on_key_down(|_event, _window, cx| cx.stop_propagation())
            .child(content)
            .into_any_element(),
    )
}

fn last_activity_label(post: &Channel) -> String {
    let timestamp = post
        .thread
        .as_ref()
        .and_then(|thread| chrono::DateTime::parse_from_rfc3339(&thread.last_activity_at).ok())
        .map(|time| time.timestamp_millis())
        .or_else(|| snowflake_timestamp_ms(&post.id));
    timestamp
        .map(|timestamp| relative_time_from_now(timestamp, chrono::Utc::now().timestamp_millis()))
        .unwrap_or_default()
}

pub fn forum_post_card(
    props: ForumPostCardProps,
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let ForumPostCardProps {
        post,
        forum,
        first_message,
        layout,
        unread,
        open,
        preview,
        focus,
        on_open,
        on_context_menu,
        on_toggle_reaction,
    } = props;
    let colors = cx.theme().colors;
    let text_colors = cx.theme().typography.colors;
    let is_gallery = layout == ForumLayout::Gallery;
    let line_clamp = if is_gallery { 2 } else { 1 };
    let thumbnail = forum_post_thumbnail(first_message).map(|attachment| attachment.url.clone());
    let applied_tag_ids = post.applied_tag_ids();
    let id_prefix = format!("forum-post-{}", post.id);

    let applied_tags = forum
        .filter(|_forum| !applied_tag_ids.is_empty())
        .and_then(|forum| {
            forum_applied_tags(&id_prefix, &forum.tags, applied_tag_ids, state, rest, cx)
        });
    let tags_row = (post.is_pinned_post() || applied_tags.is_some()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(theme_spacing(1.0))
            .when(post.is_pinned_post(), |row| {
                row.child(
                    div()
                        .id("forum-post-pinned")
                        .text_color(colors.primary)
                        .aria_label(t("chat:forum.pinned"))
                        .child(icon_slot(
                            PIN_ICON_SIZE,
                            Icon::new(IconName::PushPin).weight(Weight::Fill),
                        )),
                )
            })
            .children(applied_tags)
    });

    let title = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .min_w_0()
        .when(post.thread_locked(), |row| {
            row.child(
                div()
                    .flex_none()
                    .opacity(MUTED_ICON_OPACITY)
                    .child(icon_slot(
                        LOCK_ICON_SIZE,
                        Icon::new(IconName::LockSimple).weight(Weight::Fill),
                    )),
            )
        })
        .child(
            div()
                .typography(TypographyLevel::TitleMd)
                .font_weight(if unread {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(if unread || open {
                    text_colors.primary
                } else {
                    text_colors.secondary
                })
                .min_w_0()
                .line_clamp(line_clamp)
                .overflow_hidden()
                .child(post.name.clone().unwrap_or_default()),
        );

    let preview_line = div()
        .typography(TypographyLevel::BodySm)
        .text_color(text_colors.muted)
        .min_w_0()
        .overflow_hidden()
        .map(
            |line| match preview.filter(|_preview| first_message.is_some()) {
                Some(preview) => line.child(preview),
                None => line.child(t("chat:forum.firstMessageDeleted")),
            },
        );

    let reaction = first_message.zip(forum).and_then(|(message, forum)| {
        default_reaction(post, message, forum, on_toggle_reaction, state, rest, cx)
    });
    let footer = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(theme_spacing(2.0))
        .children(reaction)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(div().opacity(MUTED_ICON_OPACITY).child(icon_slot(
                    FOOTER_ICON_SIZE,
                    Icon::new(IconName::ChatCircle).weight(Weight::Fill),
                )))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.muted)
                        .child(forum_post_reply_count(post).to_string()),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.muted)
                .child("\u{2022}"),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.muted)
                .child(last_activity_label(post)),
        );

    let body = if is_gallery {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .h(px(GALLERY_IMAGE_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .bg(with_alpha(colors.neutral, CARD_HOVER_ALPHA))
                    .rounded_t(px(CARD_RADIUS))
                    .map(|area| match thumbnail {
                        Some(url) => area.child(
                            img(url)
                                .size_full()
                                .rounded_t(px(CARD_RADIUS))
                                .object_fit(ObjectFit::Cover),
                        ),
                        None => area.child(div().opacity(PLACEHOLDER_OPACITY).child(icon_slot(
                            GALLERY_PLACEHOLDER_ICON_SIZE,
                            Icon::new(IconName::ChatTeardropText).weight(Weight::Fill),
                        ))),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(theme_spacing(1.5))
                    .p(theme_spacing(3.0))
                    .children(tags_row)
                    .child(title)
                    .child(preview_line)
                    .child(div().flex_1())
                    .child(footer),
            )
    } else {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(4.0))
            .px(theme_spacing(4.0))
            .py(theme_spacing(3.0))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(theme_spacing(1.5))
                    .min_w_0()
                    .children(tags_row)
                    .child(title)
                    .child(preview_line)
                    .child(footer),
            )
            .when_some(thumbnail, |row, url| {
                row.child(
                    div()
                        .flex()
                        .flex_none()
                        .size(px(THUMBNAIL_SIZE))
                        .rounded(px(THUMBNAIL_RADIUS))
                        .overflow_hidden()
                        .child(
                            img(url)
                                .size_full()
                                .rounded(px(THUMBNAIL_RADIUS))
                                .object_fit(ObjectFit::Cover),
                        ),
                )
            })
    };

    let hover_background = with_alpha(colors.neutral, CARD_HOVER_ALPHA);
    let click_open = on_open.clone();
    let key_open = on_open;
    let ring = focus.ring_visible.then(|| focus_ring(px(CARD_RADIUS), cx));
    let card = paper(
        PaperProps {
            elevation: paper::embossed(3, 1),
            surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(id_prefix))
    .role(gpui::accesskit::Role::Button)
    .aria_label(SharedString::from(post.name.clone().unwrap_or_default()))
    .track_focus(&focus.handle)
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        CARD_TRANSITION,
        gpui::css_ease,
    )
    .relative()
    .flex_col()
    .rounded(px(CARD_RADIUS))
    .when(open, |card| card.border_color(colors.primary))
    .cursor_pointer()
    .hover(move |style| style.bg(hover_background))
    .on_click(move |_event, window, cx| click_open(window, cx))
    .on_key_down(move |event, window, cx| {
        let key = event.keystroke.key.as_str();
        if key != "enter" && key != "space" {
            return;
        }
        cx.stop_propagation();
        key_open(window, cx);
    })
    .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
        on_context_menu(event.position, window, cx)
    })
    .child(body)
    .children(ring);
    card.into_any_element()
}
