use std::rc::Rc;

use gpui::{App, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::{MessageReaction, ReactionEmoji};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::message::message_reaction_emoji::message_reaction_emoji;

const PILL_HEIGHT: f32 = 28.0;
const PILL_PADDING_INLINE: f32 = 8.0;
const PILL_RADIUS: f32 = 8.0;
const PILL_GAP: f32 = 6.0;
const EMOJI_SIZE: f32 = 18.0;
const ACTIVE_BACKGROUND_ALPHA: u8 = 18;
const ACTIVE_HOVER_ALPHA: u8 = 28;
const IDLE_BORDER_ALPHA: u8 = 24;
const IDLE_BACKGROUND_ALPHA: u8 = 80;
const IDLE_HOVER_ALPHA: u8 = 12;

pub type ReactionToggleHandler = Rc<dyn Fn(ReactionEmoji, &mut Window, &mut App)>;

pub fn reaction_key(emoji: &ReactionEmoji) -> String {
    match emoji {
        ReactionEmoji::Unicode { value } => format!("unicode-{value}"),
        ReactionEmoji::Expression { expression } => format!("expression-{}", expression.id),
    }
}

pub fn message_reactions(
    message_id: &str,
    reactions: &[MessageReaction],
    on_toggle: ReactionToggleHandler,
    rest: &RestClient,
    cx: &App,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let text_colors = cx.theme().typography.colors;
    let surface = colors.surface.solid();

    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(0.75))
        .mt(theme_spacing(0.5))
        .children(reactions.iter().map(|reaction| {
            let active = reaction.me;
            let emoji = reaction.emoji.clone();
            let on_toggle = on_toggle.clone();
            let hover_background = if active {
                with_alpha(colors.primary, ACTIVE_HOVER_ALPHA)
            } else {
                with_alpha(colors.neutral, IDLE_HOVER_ALPHA)
            };
            div()
                .id(SharedString::from(format!(
                    "reaction-{message_id}-{}",
                    reaction_key(&reaction.emoji)
                )))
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
                .gap(px(PILL_GAP))
                .h(px(PILL_HEIGHT))
                .px(px(PILL_PADDING_INLINE))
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
                .on_click(move |_event, window, cx| on_toggle(emoji.clone(), window, cx))
        }))
}
