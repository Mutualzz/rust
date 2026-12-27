use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, ObjectFit, Resource, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::guide_draft::GuideDraft;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{Channel, Space};
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_css_color, theme_spacing, with_alpha};

use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{ChannelNameInTextLook, channel_name_in_text};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::paper::{self, paper};
use crate::components::settings::settings_tabs::{SettingsTabChange, settings_tabs};
use crate::components::space::space_icon::space_icon;
use crate::components::space_guide::guide_welcome_card::{
    GuideWelcomeCardProps, guide_welcome_card, welcome_author, welcome_viewer_name,
};

pub const GUIDE_PREVIEW_WIDTH: f32 = 280.0;
const PREVIEW_BANNER_HEIGHT: f32 = 72.0;
const PREVIEW_ICON_SIZE: f32 = 44.0;
const PREVIEW_HEIGHT: f32 = 480.0;
const PREVIEW_RADIUS: f32 = 16.0;
const PREVIEW_ELEVATION: i8 = 1;
const PREVIEW_ELEVATION_EMBOSSED: i8 = 3;
const ICON_FRAME_RADIUS: f32 = 12.0;
const BANNER_ALPHA: u8 = 35;
const ROW_ALPHA: u8 = 8;
const ROW_RADIUS: f32 = 8.0;
const PLACEHOLDER_BORDER_ALPHA: u8 = 25;
const TODO_EMOJI_SIZE: f32 = 16.0;
const TODO_STATUS_SIZE: f32 = 16.0;
const RESOURCE_ICON_SIZE: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PreviewView {
    Joiner,
    Member,
}

pub struct GuidePreviewProps<'draft> {
    pub space: &'draft Space,
    pub draft: &'draft GuideDraft,
    pub banner: Option<Resource>,
    pub view: PreviewView,
    pub on_view_change: SettingsTabChange<PreviewView>,
}

fn preview_placeholder(label: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .justify_center()
        .p(theme_spacing(2.5))
        .rounded(px(ROW_RADIUS))
        .border_1()
        .border_dashed()
        .border_color(with_alpha(theme.colors.neutral, PLACEHOLDER_BORDER_ALPHA))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(theme.typography.colors.muted)
                .text_center()
                .child(label),
        )
        .into_any_element()
}

fn section_label(label: String) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::BOLD)
        .child(label)
        .into_any_element()
}

fn find_channel<'state>(
    state: &'state ClientState,
    channel_id: Option<&str>,
) -> Option<&'state Channel> {
    channel_id.and_then(|channel_id| state.channels.get(channel_id))
}

pub fn guide_preview(
    props: GuidePreviewProps,
    client_state: &gpui::Entity<ClientState>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let GuidePreviewProps {
        space,
        draft,
        banner,
        view,
        on_view_change,
    } = props;
    let theme = cx.theme();
    let colors = theme.colors;
    let muted = theme.typography.colors.muted;
    let row_background = with_alpha(colors.neutral, ROW_ALPHA);
    let banner_background = space
        .banner_color
        .as_deref()
        .and_then(parse_css_color)
        .unwrap_or_else(|| with_alpha(colors.primary, BANNER_ALPHA));
    let surface = colors.surface.solid();
    let (author, viewer_name, todo_channels, resource_channels) = {
        let state = client_state.read(cx);
        (
            draft
                .welcome_author_id
                .as_deref()
                .and_then(|author_id| welcome_author(state, &space.id, author_id)),
            welcome_viewer_name(state, &space.id),
            draft
                .todos
                .iter()
                .map(|todo| find_channel(state, todo.channel_id.as_deref()).cloned())
                .collect::<Vec<_>>(),
            draft
                .resources
                .iter()
                .map(|resource| find_channel(state, resource.channel_id.as_deref()).cloned())
                .collect::<Vec<_>>(),
        )
    };
    let welcome = if draft.welcome_message.trim().is_empty() {
        preview_placeholder(t("space:guide.settings.previewWelcomeEmpty"), cx)
    } else {
        guide_welcome_card(
            GuideWelcomeCardProps {
                author,
                viewer_name,
                message: draft.welcome_message.clone(),
                compact: true,
                trailing: None,
            },
            rest,
            cx,
        )
    };
    let member_view = view == PreviewView::Member;
    let status_color = if member_view {
        colors.success
    } else {
        colors.neutral
    };
    let status_icon = move || {
        if member_view {
            Icon::new(IconName::CheckCircle)
                .weight(Weight::Fill)
                .size(px(TODO_STATUS_SIZE))
        } else {
            Icon::new(IconName::Circle).size(px(TODO_STATUS_SIZE))
        }
    };
    let rules_row = space.rules_screening_enabled.unwrap_or(false).then(|| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .p(theme_spacing(1.5))
            .rounded(px(ROW_RADIUS))
            .bg(row_background)
            .child(
                div()
                    .flex()
                    .text_color(colors.primary)
                    .child(Icon::new(IconName::Scroll).size(px(TODO_STATUS_SIZE))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(t("space:guide.rulesTodo")),
            )
            .child(div().flex().text_color(status_color).child(status_icon()))
            .into_any_element()
    });
    let mut todo_rows: Vec<AnyElement> = Vec::new();
    for (todo, channel) in draft.todos.iter().zip(todo_channels) {
        let emoji = forum_tag_emoji(
            todo.emoji_id.as_deref(),
            todo.emoji_unicode.as_deref(),
            TODO_EMOJI_SIZE,
            client_state.read(cx),
            rest,
        );
        let channel_line = channel.map(|channel| {
            let in_channel = t("space:guide.settings.inChannel");
            channel_name_in_text(
                &format!("guide-preview-todo-channel-{}", todo.key),
                move |name| format!("{in_channel} #{name}"),
                channel.name.as_deref().unwrap_or_default(),
                ChannelNameInTextLook {
                    level: Some(TypographyLevel::BodyXs),
                    text_color: muted,
                    bold: false,
                },
                window,
                cx,
            )
        });
        todo_rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .p(theme_spacing(1.5))
                .rounded(px(ROW_RADIUS))
                .bg(row_background)
                .children(emoji)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(todo.title.clone()),
                        )
                        .children(channel_line),
                )
                .child(div().flex().text_color(status_color).child(status_icon()))
                .into_any_element(),
        );
    }
    let resource_rows: Vec<AnyElement> = draft
        .resources
        .iter()
        .zip(resource_channels)
        .map(|(resource, channel)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .p(theme_spacing(1.5))
                .rounded(px(ROW_RADIUS))
                .bg(row_background)
                .children(
                    channel
                        .as_ref()
                        .and_then(|channel| channel_entity_icon(channel, RESOURCE_ICON_SIZE, cx)),
                )
                .child(
                    div()
                        .min_w_0()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(resource.title.clone()),
                )
                .into_any_element()
        })
        .collect();
    let icon = space_icon(
        "guide-preview-icon",
        &space.name,
        rest.space_icon_url(space),
        false,
        PREVIEW_ICON_SIZE,
        cx,
    );
    let card = paper(
        PaperProps {
            elevation: paper::embossed(PREVIEW_ELEVATION_EMBOSSED, PREVIEW_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .id("guide-preview-card")
    .flex_col()
    .h(px(PREVIEW_HEIGHT))
    .rounded(px(PREVIEW_RADIUS))
    .overflow_y_scroll()
    .child(
        div()
            .flex()
            .flex_none()
            .h(px(PREVIEW_BANNER_HEIGHT))
            .bg(banner_background)
            .children(banner.map(|resource| {
                crate::utils::local_image::resource_img(resource)
                    .size_full()
                    .rounded_t(px(PREVIEW_RADIUS))
                    .object_fit(ObjectFit::Cover)
            })),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .px(theme_spacing(3.0))
            .pb(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .flex()
                            .self_start()
                            .relative()
                            .mt(px(-PREVIEW_ICON_SIZE / 2.0))
                            .p(theme_spacing(0.5))
                            .rounded(px(ICON_FRAME_RADIUS))
                            .bg(surface)
                            .child(icon),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(space.name.clone()),
                    ),
            )
            .child(welcome)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(section_label(t("space:guide.getStarted")))
                    .children(rules_row)
                    .children(draft.todos.is_empty().then(|| {
                        preview_placeholder(t("space:guide.settings.previewTodosEmpty"), cx)
                    }))
                    .children(todo_rows),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(section_label(t("space:guide.resourcesTitle")))
                    .children(draft.resources.is_empty().then(|| {
                        preview_placeholder(t("space:guide.settings.previewResourcesEmpty"), cx)
                    }))
                    .children(resource_rows),
            ),
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .w(px(GUIDE_PREVIEW_WIDTH))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .text_center()
                .child(t("space:guide.settings.preview")),
        )
        .child(card)
        .child(
            div()
                .flex()
                .flex_row()
                .justify_center()
                .child(settings_tabs(
                    "guide-preview-tabs",
                    vec![
                        (
                            PreviewView::Joiner,
                            t("space:guide.settings.previewJoiner").into(),
                        ),
                        (
                            PreviewView::Member,
                            t("space:guide.settings.previewMember").into(),
                        ),
                    ],
                    view,
                    Rc::clone(&on_view_change),
                    cx,
                )),
        )
        .into_any_element()
}
