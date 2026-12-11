use gpui::{AnyElement, App, SharedString, div, prelude::*};
use mutualzz_client::typing_emojis::ResolvedTypingEmojis;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::theme_spacing;

use crate::components::typing_trio::{TypingTrioProps, typing_trio};
use crate::utils::typing_emojis::resolve_user_typing_emojis;

pub const DEFAULT_EMOJI_SIZE: f32 = 14.0;
pub const DEFAULT_DOT_SIZE: f32 = 4.0;

pub struct UserTypingTrioProps<'a> {
    pub id: SharedString,
    pub user: Option<&'a User>,
    pub space_id: Option<&'a str>,
    pub emoji_size: f32,
    pub dot_size: f32,
}

pub fn user_typing_trio(
    props: UserTypingTrioProps<'_>,
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let resolved = resolve_user_typing_emojis(state, props.user, props.space_id, cx);
    resolved_typing_trio(
        props.id,
        resolved.as_ref(),
        props.emoji_size,
        props.dot_size,
        rest,
        cx,
    )
}

pub fn resolved_typing_trio(
    id: SharedString,
    resolved: Option<&ResolvedTypingEmojis>,
    emoji_size: f32,
    dot_size: f32,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let dot_color = cx.theme().typography.colors.secondary;
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(0.75))
        .children(typing_trio(
            TypingTrioProps {
                id,
                emojis: resolved.map(|resolved| &resolved.emojis),
                animation: resolved.map_or("bounce", |resolved| resolved.animation.as_str()),
                emoji_size,
                dot_size,
                dot_color,
            },
            rest,
        ))
        .into_any_element()
}
