use gpui::{AnyElement, App, ObjectFit, SharedString, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::{Channel, ChannelType, ReactionEmoji};
use mutualzz_ui::icon_slot;

use crate::components::message::message_reaction_emoji::twemoji_url;
use crate::stores::{client_state_store, rest_client_store};

pub const CHANNEL_ICON_SIZE: f32 = 16.0;

#[derive(Debug, Clone)]
pub struct ChannelCustomIcon {
    pub url: String,
    pub rounded: bool,
    pub is_emoji: bool,
}

pub fn channel_icon(channel_type: ChannelType) -> Option<Icon> {
    voice_aware_channel_icon(channel_type, false)
}

pub fn voice_aware_channel_icon(channel_type: ChannelType, voice_active: bool) -> Option<Icon> {
    match channel_type {
        ChannelType::Text => Some(Icon::new(IconName::Hash)),
        ChannelType::Forum => Some(Icon::new(IconName::ChatsTeardrop).weight(Weight::Fill)),
        ChannelType::Voice if voice_active => Some(Icon::new(IconName::Waveform)),
        ChannelType::Voice => Some(Icon::new(IconName::SpeakerSimpleHigh).weight(Weight::Fill)),
        ChannelType::Category => Some(Icon::new(IconName::Folder).weight(Weight::Fill)),
        _ => None,
    }
}

pub fn channel_custom_icon(
    channel: &Channel,
    state: &ClientState,
    rest: &RestClient,
) -> Option<ChannelCustomIcon> {
    channel.space_id.as_ref()?;
    if let Some(emoji) = state.channel_icon_emoji(channel) {
        return Some(ChannelCustomIcon {
            url: match &emoji {
                ReactionEmoji::Unicode { value } => twemoji_url(value),
                ReactionEmoji::Expression { expression } => rest.expression_url(expression),
            },
            rounded: false,
            is_emoji: true,
        });
    }
    rest.channel_icon_url(channel).map(|url| ChannelCustomIcon {
        url,
        rounded: channel.has_rounded_icon(),
        is_emoji: false,
    })
}

pub fn stored_channel_custom_icon(channel: &Channel, cx: &App) -> Option<ChannelCustomIcon> {
    let rest = rest_client_store::get(cx)?;
    let state = client_state_store::get(cx)?;
    channel_custom_icon(channel, state.read(cx), &rest)
}

pub fn channel_custom_icon_element(icon: &ChannelCustomIcon, size: f32) -> AnyElement {
    let radius = if icon.rounded { size / 2.0 } else { 0.0 };
    div()
        .flex()
        .flex_none()
        .self_center()
        .size(px(size))
        .child(
            img(SharedString::from(icon.url.clone()))
                .size_full()
                .rounded(px(radius))
                .object_fit(if icon.is_emoji {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                }),
        )
        .into_any_element()
}

pub fn channel_icon_or_glyph(
    custom_icon: Option<&ChannelCustomIcon>,
    glyph: Option<Icon>,
    size: f32,
) -> Option<AnyElement> {
    match custom_icon {
        Some(icon) => Some(channel_custom_icon_element(icon, size)),
        None => glyph.map(|glyph| icon_slot(size, glyph).into_any_element()),
    }
}

pub fn channel_entity_icon(channel: &Channel, size: f32, cx: &App) -> Option<AnyElement> {
    channel_icon_or_glyph(
        stored_channel_custom_icon(channel, cx).as_ref(),
        channel_icon(channel.channel_type),
        size,
    )
}
