use gpui::{AnyElement, App, Entity, ScrollHandle, Window, div, prelude::*, px, rems};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::parse_markdown;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_undecorated;
use crate::overlay::overlay_draggable::no_drag;
use crate::overlay::types::{OverlayChatMessage, OverlayChatSnapshot};

const GROUP_WINDOW_MS: i64 = 7 * 60 * 1000;
const AVATAR_SIZE: f32 = 28.0;
const PANEL_WIDTH_REMS: f32 = 22.0;
const LIST_MAX_HEIGHT_REMS: f32 = 18.0;
const PANEL_RADIUS: f32 = 8.0;
const PANEL_ELEVATION: i8 = 2;

pub struct OverlayChatPanelProps<'a> {
    pub chat: &'a OverlayChatSnapshot,
    pub interactive: bool,
    pub input: &'a Entity<InputState>,
    pub scroll_handle: &'a ScrollHandle,
    pub rest: &'a RestClient,
}

fn starts_group(message: &OverlayChatMessage, previous: Option<&OverlayChatMessage>) -> bool {
    previous.is_none_or(|previous| {
        previous.author_id != message.author_id
            || message.created_at_ms - previous.created_at_ms > GROUP_WINDOW_MS
    })
}

fn overlay_chat_message_row(
    message: &OverlayChatMessage,
    show_header: bool,
    chat: &OverlayChatSnapshot,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let author_color = message
        .author_color
        .as_deref()
        .and_then(mutualzz_ui_core::parse_color)
        .unwrap_or(text_colors.primary);
    let markdown = (!message.content.is_empty()).then(|| {
        let blocks = parse_markdown(&message.content);
        markdown_renderer(
            &blocks,
            MarkdownContext {
                line_clamp: None,
                line_height: None,
                key: &format!("overlay-chat-{}", message.id),
                rest,
                users: &chat.users,
                member_names: Some(&chat.member_names),
                member_cosmetics: None,
                roles: &chat.roles,
                text_color: text_colors.primary,
                font_weight: None,
                level: Some(TypographyLevel::BodySm),
                emoji_only: false,
                font_scale: 1.0,
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
            },
            window,
            cx,
        )
    });
    let attachment = message.has_attachments.then(|| {
        div()
            .typography(TypographyLevel::BodySm)
            .child(t("chat:overlay.attachment"))
    });
    let avatar = show_header.then(|| {
        user_avatar_undecorated(
            message.author.as_ref(),
            rest,
            AVATAR_SIZE,
            message.member_avatar.as_deref(),
            cx,
        )
    });
    let header = show_header.then(|| {
        div()
            .flex()
            .flex_row()
            .items_baseline()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .typography(TypographyLevel::LabelSm)
                    .text_color(author_color)
                    .child(message.author_name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(text_colors.muted)
                    .child(message.time.clone()),
            )
    });

    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.75))
        .when(show_header, |row| row.pt(theme_spacing(1.5)))
        .child(div().flex().flex_none().w(px(AVATAR_SIZE)).children(avatar))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .children(header)
                .children(markdown)
                .children(attachment),
        )
        .into_any_element()
}

pub fn overlay_chat_panel(
    props: OverlayChatPanelProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let OverlayChatPanelProps {
        chat,
        interactive,
        input,
        scroll_handle,
        rest,
    } = props;
    let secondary = cx.theme().typography.colors.secondary;
    let rows: Vec<AnyElement> = chat
        .messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let previous = index
                .checked_sub(1)
                .and_then(|previous| chat.messages.get(previous));
            overlay_chat_message_row(
                message,
                starts_group(message, previous),
                chat,
                rest,
                window,
                cx,
            )
        })
        .collect();
    let composer = (interactive && chat.can_send).then(|| {
        no_drag().child(Input::new(
            "overlay-chat-input",
            input,
            InputProps {
                size: SizeValue::Size(Size::Sm),
                full_width: true,
                ..InputProps::default()
            },
        ))
    });

    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: PANEL_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .w(rems(PANEL_WIDTH_REMS))
    .rounded(px(PANEL_RADIUS))
    .p(theme_spacing(1.5))
    .flex_col()
    .gap(theme_spacing(1.0))
    .children(chat.channel_name.clone().map(|channel_name| {
        div()
            .px(theme_spacing(1.0))
            .typography(TypographyLevel::LabelXs)
            .text_color(secondary)
            .child(channel_name)
    }))
    .child(
        div()
            .id("overlay-chat-list")
            .flex()
            .flex_col()
            .px(theme_spacing(1.0))
            .max_h(rems(LIST_MAX_HEIGHT_REMS))
            .overflow_y_scroll()
            .track_scroll(scroll_handle)
            .children(rows),
    )
    .children(composer)
    .into_any_element()
}
