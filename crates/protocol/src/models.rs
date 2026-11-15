use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyPayload {
    pub session_id: String,
    pub user: User,
    pub spaces: Vec<Space>,
    pub channels: Vec<Channel>,
    pub settings: Option<UserSettings>,
    pub read_states: Option<Vec<ReadStatePayload>>,
}

pub const READ_STATE_TYPE_MESSAGES: u8 = 0;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadStatePayload {
    pub id: String,
    pub last_acked_id: Option<String>,
    #[serde(default)]
    pub mention_count: u32,
    #[serde(rename = "type", default)]
    pub state_type: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageAckPayload {
    pub channel_id: String,
    pub last_acked_id: Option<String>,
    #[serde(default)]
    pub mention_count: u32,
    #[serde(rename = "type", default)]
    pub state_type: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MessageMention {
    #[serde(rename = "type")]
    pub mention_type: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    pub current_theme: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

impl User {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub channels: Option<Vec<Channel>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub channel_type: ChannelType,
    pub space_id: Option<String>,
    pub name: Option<String>,
    pub position: i32,
    pub parent_id: Option<String>,
    pub last_message_id: Option<String>,
    pub recipients: Option<Vec<User>>,
}

impl Channel {
    pub fn is_direct_message(&self) -> bool {
        matches!(self.channel_type, ChannelType::Dm | ChannelType::GroupDm)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDeletePayload {
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "u8")]
pub enum ChannelType {
    Text,
    Voice,
    Category,
    Dm,
    GroupDm,
    Unknown(u8),
}

impl From<u8> for ChannelType {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Text,
            1 => Self::Voice,
            2 => Self::Category,
            3 => Self::Dm,
            4 => Self::GroupDm,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub content: Option<String>,
    pub created_at: String,
    pub author_id: String,
    pub author: Option<User>,
    pub edited: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDeletePayload {
    pub id: String,
    pub channel_id: String,
}
