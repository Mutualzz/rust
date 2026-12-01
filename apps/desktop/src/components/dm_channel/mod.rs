pub mod bridge_channel_list;
pub mod dm_call_view;
pub mod dm_channel_create;
pub mod dm_channel_header;
pub mod dm_channel_item;
pub mod dm_channel_list;
pub mod dm_group_avatar;
pub mod dm_group_member_list;
pub mod group_dm_add_recipient;
pub mod group_dm_edit;
pub mod recipient_row;

use std::collections::HashMap;

use mutualzz_client::RestClient;
use mutualzz_protocol::User;

pub const GROUP_DM_MAX_RECIPIENTS: usize = 10;

#[derive(Clone)]
pub struct DmViewData {
    pub is_group: bool,
    pub title: String,
    pub conversation: String,
    pub recipient: Option<User>,
    pub all_recipients: Vec<User>,
    pub icon_url: Option<String>,
    pub rounded_icon: bool,
    pub owner_id: Option<String>,
    pub statuses: HashMap<String, String>,
    pub summaries: HashMap<String, crate::components::presence::ActivitySummary>,
    pub is_full: bool,
    pub rest: RestClient,
}
