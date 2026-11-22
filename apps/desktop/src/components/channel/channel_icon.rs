use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::ChannelType;

pub const CHANNEL_ICON_SIZE: f32 = 16.0;

pub fn channel_icon(channel_type: ChannelType) -> Option<Icon> {
    match channel_type {
        ChannelType::Text => Some(Icon::new(IconName::Hash)),
        ChannelType::Voice => Some(Icon::new(IconName::SpeakerSimpleHigh).weight(Weight::Fill)),
        _ => None,
    }
}
