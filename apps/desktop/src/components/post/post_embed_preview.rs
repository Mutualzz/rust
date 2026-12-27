use mutualzz_i18n::{t, t_count};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ImageSource, ObjectFit, SharedString, Window, div, hsla, img,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_protocol::{Attachment, EmbedPost};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::paper::{self, paper};
use crate::components::skeletons::post_skeleton::post_embed_skeleton;
use crate::components::user::user_avatar::user_avatar;
use crate::components::views::text_channel_view::message::header_time;
use crate::stores::{post_store, query_client, video_thumbnail_store};
use mutualzz_client::posts::Post;

const PREVIEW_WIDTH: f32 = 320.0;
const PREVIEW_RADIUS: f32 = 8.0;
const AUTHOR_AVATAR_SIZE: f32 = 28.0;
const THUMB_SIZE: f32 = 64.0;
const THUMB_RADIUS: f32 = 8.0;
const THUMB_BACKGROUND_ALPHA: f32 = 0.06;
const VIDEO_SCRIM_ALPHA: f32 = 0.25;
const OVERFLOW_SCRIM_ALPHA: f32 = 0.55;
const PLAY_ICON_SIZE: f32 = 18.0;
const FILE_ICON_SIZE: f32 = 20.0;
const MAX_VISIBLE_ATTACHMENTS: usize = 4;
const SINGLE_MEDIA_MAX_HEIGHT: f32 = 200.0;
const SINGLE_MEDIA_DEFAULT_ASPECT_RATIO: f32 = 16.0 / 9.0;
const SINGLE_MEDIA_PLAY_ICON_SIZE: f32 = 32.0;
const CONTENT_LINE_CLAMP: usize = 4;

pub type OpenPost = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct PostPreviewProps<'a> {
    pub key: String,
    pub rest: &'a RestClient,
    pub on_open: OpenPost,
    pub compact: bool,
}

fn preview_card(compact: bool, border: gpui::Hsla, cx: &App) -> mutualzz_ui::Surface {
    paper(paper::default_props(), cx)
        .map(|preview| {
            if compact {
                preview.w_full()
            } else {
                preview.w(px(PREVIEW_WIDTH))
            }
        })
        .max_w(gpui::relative(1.0))
        .rounded(px(PREVIEW_RADIUS))
        .p(theme_spacing(2.0))
        .border_1()
        .border_color(border)
}

pub fn post_embed_preview(
    embed: &EmbedPost,
    props: PostPreviewProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let resolve_rest = props.rest.clone();
    let resolve_id = embed.id.clone();
    window.use_keyed_state(
        SharedString::from(format!("{}-resolve", props.key)),
        cx,
        move |_window, cx| post_store::resolve_embed(&resolve_id, &resolve_rest, cx),
    );
    if let Some(post) = post_store::post(&embed.id, cx) {
        return loaded_preview(&post, props, window, cx);
    }
    let state = query_client::state(&post_store::embed_key(&embed.id), cx);
    let surface = cx.theme().colors.surface.solid();
    if state.is_error() || !state.is_loading() {
        let secondary = cx.theme().typography.colors.secondary;
        return preview_card(props.compact, surface, cx)
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .child(Icon::new(IconName::Prohibit))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(secondary)
                    .child(t("chat:feed.empty.postUnavailable")),
            )
            .into_any_element();
    }
    div()
        .id(SharedString::from(format!(
            "post-embed-loading-{}",
            props.key
        )))
        .role(gpui::accesskit::Role::Status)
        .aria_label(t("chat:feed.embed.loadingPost"))
        .child(
            preview_card(props.compact, surface, cx)
                .flex_col()
                .child(post_embed_skeleton(&props.key)),
        )
        .into_any_element()
}

fn is_media_attachment(attachment: &Attachment) -> bool {
    attachment.content_type.starts_with("image/") || attachment.content_type.starts_with("video/")
}

fn single_media_preview(attachment: &Attachment, cx: &mut App) -> AnyElement {
    let is_video = attachment.content_type.starts_with("video/");
    let aspect_ratio = match (attachment.width, attachment.height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => width as f32 / height as f32,
        _ => SINGLE_MEDIA_DEFAULT_ASPECT_RATIO,
    };
    let source = if is_video {
        video_thumbnail_store::get(&attachment.url, cx).map(ImageSource::Render)
    } else {
        Some(ImageSource::from(attachment.url.clone()))
    };
    div()
        .relative()
        .flex()
        .w_full()
        .max_h(px(SINGLE_MEDIA_MAX_HEIGHT))
        .aspect_ratio(aspect_ratio)
        .rounded(px(THUMB_RADIUS))
        .overflow_hidden()
        .bg(hsla(0.0, 0.0, 1.0, THUMB_BACKGROUND_ALPHA))
        .when_some(source, |preview, source| {
            preview.child(
                img(source)
                    .rounded(px(THUMB_RADIUS))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        })
        .when(is_video, |preview| {
            preview.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(hsla(0.0, 0.0, 0.0, VIDEO_SCRIM_ALPHA))
                    .child(
                        Icon::new(IconName::Play)
                            .weight(Weight::Fill)
                            .size(px(SINGLE_MEDIA_PLAY_ICON_SIZE))
                            .color(hsla(0.0, 0.0, 1.0, 1.0)),
                    ),
            )
        })
        .into_any_element()
}

fn attachment_thumb(
    attachment: &Attachment,
    overlay_count: Option<usize>,
    cx: &mut App,
) -> AnyElement {
    let is_image = attachment.content_type.starts_with("image/");
    let is_video = attachment.content_type.starts_with("video/");
    let video_frame = is_video
        .then(|| video_thumbnail_store::get(&attachment.url, cx))
        .flatten();
    let white = hsla(0.0, 0.0, 1.0, 1.0);
    let scrim = |alpha: f32| {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0.0, 0.0, 0.0, alpha))
    };
    div()
        .relative()
        .flex()
        .flex_none()
        .size(px(THUMB_SIZE))
        .rounded(px(THUMB_RADIUS))
        .overflow_hidden()
        .bg(hsla(0.0, 0.0, 1.0, THUMB_BACKGROUND_ALPHA))
        .when(is_image, |thumb| {
            thumb.child(
                img(attachment.url.clone())
                    .rounded(px(THUMB_RADIUS))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        })
        .when_some(video_frame, |thumb, frame| {
            thumb.child(
                img(ImageSource::Render(frame))
                    .rounded(px(THUMB_RADIUS))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        })
        .when(is_video, |thumb| {
            thumb.child(
                scrim(VIDEO_SCRIM_ALPHA).child(
                    Icon::new(IconName::Play)
                        .weight(Weight::Fill)
                        .size(px(PLAY_ICON_SIZE))
                        .color(white),
                ),
            )
        })
        .when(!is_image && !is_video, |thumb| {
            thumb.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(IconName::File).size(px(FILE_ICON_SIZE))),
            )
        })
        .when_some(overlay_count, |thumb, count| {
            thumb.child(
                scrim(OVERFLOW_SCRIM_ALPHA).child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(white)
                        .child(format!("+{count}")),
                ),
            )
        })
        .into_any_element()
}

fn loaded_preview(
    post: &Post,
    props: PostPreviewProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let created_label = header_time(&post.created_at);
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    let primary = theme.colors.primary;
    let info = theme.colors.info;
    let attachments = post.attachments.clone();
    let hashtags = post.hashtags.clone();
    let content = post.content.clone().filter(|content| !content.is_empty());
    let visible_count = attachments.len().min(MAX_VISIBLE_ATTACHMENTS);
    let hidden_count = attachments.len() - visible_count;
    let author_name = post
        .author
        .as_ref()
        .map(|author| author.display_name().to_owned())
        .unwrap_or_else(|| t("chat:unknownUser").to_owned());

    let body = match &content {
        Some(content) => {
            let blocks = parse_markdown_with_role(content, MarkdownRole::Profile);
            let users = HashMap::new();
            Some(
                div()
                    .child(markdown_renderer(
                        &blocks,
                        MarkdownContext {
                            line_clamp: Some(CONTENT_LINE_CLAMP),
                            line_height: None,
                            on_open_profile: None,
                            block_effect: None,
                            block_fill: None,
                            key: &format!("{}-content", props.key),
                            rest: props.rest,
                            users: &users,
                            member_names: None,
                            member_cosmetics: None,
                            roles: &[],
                            text_color: text_colors.primary,
                            font_weight: None,
                            level: Some(TypographyLevel::BodySm),
                            emoji_only: false,
                            font_scale: 1.0,
                        },
                        window,
                        cx,
                    ))
                    .into_any_element(),
            )
        }
        None if attachments.len() == 1 && is_media_attachment(&attachments[0]) => {
            Some(single_media_preview(&attachments[0], cx))
        }
        None => (!attachments.is_empty()).then(|| {
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .children(attachments.iter().take(visible_count).enumerate().map(
                    |(position, attachment)| {
                        let overlay = (position + 1 == visible_count && hidden_count > 0)
                            .then_some(hidden_count);
                        attachment_thumb(attachment, overlay, cx)
                    },
                ))
                .into_any_element()
        }),
    };
    let attachment_note = (content.is_some() && !attachments.is_empty()).then(|| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(text_colors.secondary)
            .child(t_count(
                "chat:feed.embed.attachments",
                attachments.len() as i64,
                &[],
            ))
    });
    let hashtag_row = (!hashtags.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .children(hashtags.iter().map(|hashtag| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(info)
                    .child(format!("#{}", hashtag.tag))
            }))
    });
    let on_open = props.on_open.clone();

    preview_card(props.compact, primary, cx)
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .child(user_avatar(
                            post.author.as_ref(),
                            props.rest,
                            AUTHOR_AVATAR_SIZE,
                            false,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(author_name),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(text_colors.secondary)
                                        .child(created_label),
                                ),
                        ),
                )
                .child(
                    Tooltip::new(
                        SharedString::from(format!("{}-open-tooltip", props.key)),
                        crate::components::tooltip::props(t("chat:feed.actions.openPost")),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("{}-open", props.key)),
                            Icon::new(IconName::ArrowSquareOut),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(move |_event, window, cx| on_open(window, cx)),
                    ),
                ),
        )
        .children(body)
        .children(attachment_note)
        .children(hashtag_row)
        .into_any_element()
}
