use gpui::{AnyElement, App, ObjectFit, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::{SpaceTrait, TypingEmoji};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::message::message_reaction_emoji::twemoji_url;

const EMOJI_SIZE: f32 = 16.0;
const PILL_BACKGROUND_ALPHA: u8 = 10;

pub fn trait_emoji_url(emoji: &TypingEmoji, rest: &RestClient) -> String {
    match emoji {
        TypingEmoji::Unicode { value } => twemoji_url(value),
        TypingEmoji::Expression {
            id,
            animated,
            asset_hash,
            ..
        } => rest.typing_emoji_url(id, *animated, asset_hash),
    }
}

pub fn space_trait_pill(space_trait: &SpaceTrait, rest: &RestClient, cx: &App) -> AnyElement {
    space_trait_pill_with_end(space_trait, None, rest, cx)
}

pub fn space_trait_pill_with_end(
    space_trait: &SpaceTrait,
    end_decorator: Option<AnyElement>,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let neutral = cx.theme().colors.neutral;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .rounded_full()
        .py(theme_spacing(0.75))
        .pl(theme_spacing(2.0))
        .pr(theme_spacing(if end_decorator.is_some() {
            0.75
        } else {
            2.0
        }))
        .bg(with_alpha(neutral, PILL_BACKGROUND_ALPHA))
        .children(space_trait.emoji.as_ref().map(|emoji| {
            img(trait_emoji_url(emoji, rest))
                .size(px(EMOJI_SIZE))
                .object_fit(ObjectFit::Contain)
        }))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(space_trait.text.clone()),
        )
        .children(end_decorator)
        .into_any_element()
}
