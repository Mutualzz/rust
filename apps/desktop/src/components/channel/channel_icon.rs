use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::ChannelType;

pub const CHANNEL_ICON_SIZE: f32 = 16.0;

pub fn channel_icon(channel_type: ChannelType) -> Option<Icon> {
    voice_aware_channel_icon(channel_type, false)
}

pub fn voice_aware_channel_icon(channel_type: ChannelType, voice_active: bool) -> Option<Icon> {
    match channel_type {
        ChannelType::Text => Some(Icon::new(IconName::Hash)),
        ChannelType::Forum => Some(Icon::new(IconName::ChatsTeardrop).weight(Weight::Fill)),
        ChannelType::Voice if voice_active => Some(Icon::new(IconName::Waveform)),
        ChannelType::Voice => Some(Icon::new(IconName::SpeakerSimpleHigh).weight(Weight::Fill)),
        _ => None,
    }
}
