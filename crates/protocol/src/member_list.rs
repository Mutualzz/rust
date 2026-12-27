use serde::{Deserialize, Serialize};

use crate::models::{PresencePayload, User};

pub const MEMBER_LIST_CHUNK_SIZE: usize = 100;
pub const MAX_MEMBER_LIST_WINDOW_CHUNKS: usize = 5;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMemberPayload {
    pub space_id: String,
    pub user_id: String,
    pub user: Option<User>,
    pub nickname: Option<String>,
    pub avatar: Option<String>,
    #[serde(default)]
    pub display_name_style: Option<crate::DisplayNameStyle>,
    #[serde(default)]
    pub typing_emojis: Option<crate::TypingEmojis>,
    #[serde(default)]
    pub typing_emoji_animation: Option<String>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    pub presence: Option<PresencePayload>,
    #[serde(default)]
    pub roles: Option<Vec<crate::MemberRole>>,
    #[serde(default)]
    pub equipped_cosmetics: Option<crate::EquippedCosmetics>,
    #[serde(default)]
    pub timeout_until: Option<String>,
    #[serde(default)]
    pub joined_at: Option<String>,
    #[serde(default, deserialize_with = "crate::models::bitfield_bits")]
    pub flags: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MemberListGroupSummary {
    pub id: String,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum MemberListWindowItem {
    Group { group: MemberListGroupSummary },
    Member { member: Box<SpaceMemberPayload> },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op")]
pub enum MemberListWindowOperation {
    #[serde(rename = "INSERT")]
    Insert {
        index: usize,
        #[serde(default)]
        item: Option<MemberListWindowItem>,
    },
    #[serde(rename = "DELETE")]
    Delete { index: usize },
    #[serde(rename = "UPDATE")]
    Update {
        index: usize,
        item: Option<MemberListWindowItem>,
    },
    #[serde(rename = "SYNC")]
    Sync {
        range: (usize, usize),
        items: Vec<Option<MemberListWindowItem>>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberListWindowPayload {
    pub space_id: String,
    pub list_id: String,
    pub channel_id: String,
    pub member_count: usize,
    pub groups: Vec<MemberListGroupSummary>,
    pub chunks: Vec<usize>,
    pub reset: bool,
    pub ops: Vec<MemberListWindowOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LazyRequestPayload {
    pub space_id: String,
    pub channel_id: String,
    pub chunks: Vec<usize>,
}
