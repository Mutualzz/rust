use gpui_phosphor::IconName;
use mutualzz_client::ClientState;
use mutualzz_client::permissions::{
    PERMISSION_CREATE_INVITES, PERMISSION_MANAGE_CHANNELS, PERMISSION_MANAGE_ROLES,
};
use mutualzz_protocol::{Channel, ChannelType};

use crate::components::settings::types::{
    SettingsCategory, SettingsPage, without_empty_categories,
};

pub fn channel_settings_categories(
    state: &ClientState,
    channel: &Channel,
) -> Vec<SettingsCategory> {
    let visible = |page: SettingsPage, permission: u64| {
        state
            .has_channel_permission(&channel.id, permission)
            .then_some(page)
    };
    let is_category = channel.channel_type == ChannelType::Category;
    let pages = [
        visible(
            SettingsPage::new(
                "overview",
                "space:channels.pages.overview",
                IconName::PaintBrush,
            ),
            PERMISSION_MANAGE_CHANNELS,
        ),
        visible(
            SettingsPage::new(
                "forum",
                "space:channels.pages.forum",
                IconName::ChatsTeardrop,
            ),
            PERMISSION_MANAGE_CHANNELS,
        )
        .filter(|_page| channel.is_forum()),
        visible(
            SettingsPage::new(
                "permissions",
                "space:channels.pages.permissions",
                IconName::GearSix,
            )
            .full_width(),
            PERMISSION_MANAGE_ROLES,
        ),
        visible(
            SettingsPage::new(
                "invites",
                "space:channels.pages.invites",
                IconName::PaperPlaneTilt,
            ),
            PERMISSION_CREATE_INVITES,
        )
        .filter(|_page| !is_category),
    ]
    .into_iter()
    .flatten()
    .collect();
    without_empty_categories(vec![SettingsCategory::new("channel", None, pages)])
}
