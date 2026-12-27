use gpui::{AnyElement, App, Hsla, Window, prelude::*};
use mutualzz_client::markdown::{MarkdownRole, MentionKind, parse_markdown_with_role};
use mutualzz_ui::pointer_events_none;
use mutualzz_ui_core::TypographyLevel;

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::views::text_channel_view::message::{markdown_has_mentions, mention_users};
use crate::stores::{client_state_store, rest_client_store};

pub fn channel_topic_preview(
    key: &str,
    channel_id: &str,
    topic: &str,
    text_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let rest = rest_client_store::get(cx)?;
    let client_state = client_state_store::get(cx)?;
    let blocks = parse_markdown_with_role(topic, MarkdownRole::Channel);
    let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
        client_state.read(cx).roles_for_channel(channel_id).to_vec()
    } else {
        Vec::new()
    };
    let (users, member_names, member_cosmetics) =
        mention_users(&blocks, &[], &client_state, channel_id, cx);
    let rendered = markdown_renderer(
        &blocks,
        MarkdownContext {
            key,
            rest: &rest,
            users: &users,
            member_names: Some(&member_names),
            member_cosmetics: Some(&member_cosmetics),
            roles: &roles,
            text_color,
            font_weight: None,
            level: Some(TypographyLevel::BodySm),
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
            line_clamp: Some(1),
            line_height: None,
        },
        window,
        cx,
    );
    Some(pointer_events_none(rendered).into_any_element())
}
