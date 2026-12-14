use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use mutualzz_client::markdown::emoji_for_unicode;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{conjunction_list, t_args, t_count};
use mutualzz_protocol::{MessageReaction, ReactionEmoji, User};
use mutualzz_ui::{
    ActiveTheme, Skeleton, SkeletonLength, SkeletonProps, StyledTypography, Tooltip, TooltipProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::message::message_reaction_emoji::message_reaction_emoji;
use crate::stores::query_client;

const PILL_HEIGHT: f32 = 28.0;
const PILL_PADDING_INLINE: f32 = 2.0;
const PILL_RADIUS: f32 = 8.0;
const PILL_GAP: f32 = 1.5;
const EMOJI_SIZE: f32 = 18.0;
const ACTIVE_BACKGROUND_ALPHA: u8 = 18;
const ACTIVE_HOVER_ALPHA: u8 = 28;
const IDLE_BORDER_ALPHA: u8 = 24;
const IDLE_BACKGROUND_ALPHA: u8 = 80;
const IDLE_HOVER_ALPHA: u8 = 12;
const REACTION_TOOLTIP_USER_LIMIT: u32 = 3;
const TOOLTIP_EMOJI_SIZE: f32 = 40.0;
const TOOLTIP_GAP: f32 = 3.0;
const TOOLTIP_MAX_WIDTH: f32 = 260.0;
const TOOLTIP_SKELETON_WIDTH: f32 = 160.0;
const TOOLTIP_SKELETON_LINES: usize = 2;

pub type ReactionToggleHandler = Rc<dyn Fn(ReactionEmoji, &mut Window, &mut App)>;

struct ReactionUsers {
    count: u32,
    users: Vec<User>,
}

pub fn reaction_key(emoji: &ReactionEmoji) -> String {
    match emoji {
        ReactionEmoji::Unicode { value } => format!("unicode-{value}"),
        ReactionEmoji::Expression { expression } => format!("expression-{}", expression.id),
    }
}

fn reaction_users_key(message_id: &str, emoji: &ReactionEmoji) -> QueryKey {
    QueryKey::new([
        "reaction-users".to_owned(),
        message_id.to_owned(),
        reaction_key(emoji),
    ])
}

fn reaction_emoji_label(emoji: &ReactionEmoji) -> String {
    match emoji {
        ReactionEmoji::Unicode { value } => match emoji_for_unicode(value) {
            Some(default_emoji) if default_emoji.name != default_emoji.unicode => {
                format!(":{}:", default_emoji.name)
            }
            _ => value.clone(),
        },
        ReactionEmoji::Expression { expression } => format!(":{}:", expression.name),
    }
}

fn reaction_users_text(names: &[String], count: u32, emoji_label: &str) -> String {
    let remaining = i64::from(count) - names.len() as i64;
    if remaining > 0 {
        t_count(
            "chat:message.reactedByMore",
            remaining,
            &[("names", &names.join(", ")), ("emoji", &emoji_label)],
        )
    } else {
        t_args(
            "chat:message.reactedBy",
            &[("names", &conjunction_list(names)), ("emoji", &emoji_label)],
        )
    }
}

fn load_reaction_users(
    key: &QueryKey,
    rest: &RestClient,
    channel_id: &str,
    message_id: &str,
    emoji: &ReactionEmoji,
    count: u32,
    cx: &mut App,
) {
    let loaded_count = query_client::data::<ReactionUsers>(key, cx).map(|loaded| loaded.count);
    if loaded_count == Some(count) {
        return;
    }
    let rest = rest.clone();
    let channel_id = channel_id.to_owned();
    let message_id = message_id.to_owned();
    let emoji = emoji.clone();
    query_client::ensure(
        key,
        QueryOptions {
            stale_time: Duration::ZERO,
            retry: 0,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let channel_id = channel_id.clone();
            let message_id = message_id.clone();
            let emoji = emoji.clone();
            async move {
                let users = rest
                    .reaction_users(
                        &channel_id,
                        &message_id,
                        &emoji,
                        REACTION_TOOLTIP_USER_LIMIT,
                    )
                    .await?;
                Ok(ReactionUsers { count, users })
            }
        },
        cx,
    );
}

fn reaction_tooltip_content(
    element_id: &str,
    reaction: &MessageReaction,
    names: Option<Vec<String>>,
    rest: &RestClient,
) -> AnyElement {
    let label = match names {
        Some(names) => div()
            .min_w_0()
            .child(reaction_users_text(
                &names,
                reaction.count,
                &reaction_emoji_label(&reaction.emoji),
            ))
            .into_any_element(),
        None => Skeleton::new(
            SharedString::from(format!("{element_id}-skeleton")),
            SkeletonProps {
                width: Some(SkeletonLength::Pixels(TOOLTIP_SKELETON_WIDTH)),
                lines: TOOLTIP_SKELETON_LINES,
                ..SkeletonProps::default()
            },
        )
        .into_any_element(),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(TOOLTIP_GAP))
        .max_w(px(TOOLTIP_MAX_WIDTH))
        .child(message_reaction_emoji(
            &reaction.emoji,
            TOOLTIP_EMOJI_SIZE,
            rest,
        ))
        .child(label)
        .into_any_element()
}

pub fn message_reactions(
    channel_id: &str,
    message_id: &str,
    reactions: &[MessageReaction],
    on_toggle: ReactionToggleHandler,
    rest: &RestClient,
    client_state: &Entity<ClientState>,
    cx: &App,
) -> impl IntoElement {
    let state = client_state.read(cx);
    let space_id = state
        .channels
        .get(channel_id)
        .and_then(|channel| channel.space_id.as_deref());

    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(0.75))
        .mt(theme_spacing(1.5))
        .children(reactions.iter().map(|reaction| {
            message_reaction_pill(
                ReactionPillContext {
                    channel_id,
                    message_id,
                    space_id,
                    on_toggle: on_toggle.clone(),
                },
                reaction,
                rest,
                state,
                cx,
            )
        }))
}

pub struct ReactionPillContext<'context> {
    pub channel_id: &'context str,
    pub message_id: &'context str,
    pub space_id: Option<&'context str>,
    pub on_toggle: ReactionToggleHandler,
}

pub fn message_reaction_pill(
    context: ReactionPillContext,
    reaction: &MessageReaction,
    rest: &RestClient,
    state: &ClientState,
    cx: &App,
) -> AnyElement {
    let ReactionPillContext {
        channel_id,
        message_id,
        space_id,
        on_toggle,
    } = context;
    let colors = cx.theme().colors;
    let text_colors = cx.theme().typography.colors;
    let surface = colors.surface.solid();
    let active = reaction.me;
    let emoji = reaction.emoji.clone();
    let hover_background = if active {
        with_alpha(colors.primary, ACTIVE_HOVER_ALPHA)
    } else {
        with_alpha(colors.neutral, IDLE_HOVER_ALPHA)
    };
    let element_id = format!("reaction-{message_id}-{}", reaction_key(&reaction.emoji));
    let users_key = reaction_users_key(message_id, &reaction.emoji);
    let names = query_client::data::<ReactionUsers>(&users_key, cx).map(|loaded| {
        loaded
            .users
            .iter()
            .map(|user| {
                space_id
                    .and_then(|space_id| state.known_member_nickname(space_id, &user.id))
                    .unwrap_or(user.display_name())
                    .to_owned()
            })
            .collect::<Vec<_>>()
    });
    let load_rest = rest.clone();
    let load_channel_id = channel_id.to_owned();
    let load_message_id = message_id.to_owned();
    let load_emoji = reaction.emoji.clone();
    let count = reaction.count;

    Tooltip::new(
        SharedString::from(format!("{element_id}-tooltip")),
        TooltipProps {
            typography_level: TypographyLevel::BodySm,
            ..crate::components::tooltip::props("")
        },
    )
    .content(reaction_tooltip_content(&element_id, reaction, names, rest))
    .on_open_change(move |open, cx| {
        if open {
            load_reaction_users(
                &users_key,
                &load_rest,
                &load_channel_id,
                &load_message_id,
                &load_emoji,
                count,
                cx,
            );
        }
    })
    .child(
        div()
            .id(SharedString::from(element_id))
            .role(gpui::accesskit::Role::Button)
            .aria_label(t_args(
                "chat:a11y.toggleReaction",
                &[("value", &reaction.count)],
            ))
            .transition_properties(
                &[
                    gpui::TransitionProperty::Background,
                    gpui::TransitionProperty::BorderColor,
                ],
                std::time::Duration::from_millis(120),
                gpui::css_ease,
            )
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(PILL_GAP))
            .h(px(PILL_HEIGHT))
            .px(theme_spacing(PILL_PADDING_INLINE))
            .rounded(px(PILL_RADIUS))
            .border_1()
            .border_color(if active {
                colors.primary
            } else {
                with_alpha(colors.neutral, IDLE_BORDER_ALPHA)
            })
            .bg(if active {
                with_alpha(colors.primary, ACTIVE_BACKGROUND_ALPHA)
            } else {
                with_alpha(surface, IDLE_BACKGROUND_ALPHA)
            })
            .cursor_pointer()
            .hover(move |style| style.bg(hover_background))
            .child(message_reaction_emoji(&reaction.emoji, EMOJI_SIZE, rest))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(if active {
                        text_colors.primary
                    } else {
                        text_colors.muted
                    })
                    .child(reaction.count.to_string()),
            )
            .on_click(move |_event, window, cx| on_toggle(emoji.clone(), window, cx)),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn unicode_label_uses_the_first_shortcode() {
        let emoji = ReactionEmoji::Unicode {
            value: "🖤".to_owned(),
        };
        assert_eq!(reaction_emoji_label(&emoji), ":black_heart:");
    }

    #[test]
    fn unknown_unicode_label_falls_back_to_the_value() {
        let emoji = ReactionEmoji::Unicode {
            value: "not-an-emoji".to_owned(),
        };
        assert_eq!(reaction_emoji_label(&emoji), "not-an-emoji");
    }

    #[test]
    fn everyone_shown_uses_a_conjunction_list() {
        assert_eq!(
            reaction_users_text(&names(&["Ann"]), 1, ":x:"),
            ":x: Reacted by Ann"
        );
        assert_eq!(
            reaction_users_text(&names(&["Ann", "Bo", "Cy"]), 3, ":x:"),
            ":x: Reacted by Ann, Bo, and Cy"
        );
    }

    #[test]
    fn hidden_users_are_counted_with_plurals() {
        assert_eq!(
            reaction_users_text(&names(&["Ann", "Bo", "Cy"]), 4, ":x:"),
            ":x: Reacted by Ann, Bo, Cy and 1 Other"
        );
        assert_eq!(
            reaction_users_text(&names(&["Ann", "Bo", "Cy"]), 6, ":x:"),
            ":x: Reacted by Ann, Bo, Cy and 3 Others"
        );
    }
}
