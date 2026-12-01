use serde::{Deserialize, Deserializer, Serialize};

pub const VOICE_CLIENT_MINECRAFT: &str = "minecraft";

fn nullable_id<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::String(id)) if id != "null" && !id.is_empty() => Some(id),
        Some(serde_json::Value::Number(number)) => Some(number.to_string()),
        _ => None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceState {
    pub user_id: String,
    #[serde(default, deserialize_with = "nullable_id")]
    pub space_id: Option<String>,
    #[serde(default, deserialize_with = "nullable_id")]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub self_mute: bool,
    #[serde(default)]
    pub self_deaf: bool,
    #[serde(default)]
    pub self_video: bool,
    #[serde(default)]
    pub self_stream: bool,
    #[serde(default)]
    pub space_mute: bool,
    #[serde(default)]
    pub space_deaf: bool,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub updated_at: Option<i64>,
    #[serde(default)]
    pub joined_at: Option<i64>,
    #[serde(default)]
    pub client: Option<String>,
}

impl VoiceState {
    pub fn is_minecraft(&self) -> bool {
        self.client.as_deref() == Some(VOICE_CLIENT_MINECRAFT)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStateSyncPayload {
    pub channel_id: String,
    #[serde(default)]
    pub states: Vec<VoiceState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceServerUpdatePayload {
    pub room_id: String,
    #[serde(default, deserialize_with = "nullable_id")]
    pub space_id: Option<String>,
    pub channel_id: String,
    pub voice_endpoint: String,
    pub voice_token: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallStatus {
    Ringing,
    Active,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCall {
    pub id: String,
    pub channel_id: String,
    pub initiator_id: String,
    pub status: CallStatus,
    #[serde(default)]
    pub silent: bool,
    #[serde(default)]
    pub ringing: Vec<String>,
    #[serde(default)]
    pub accepted: Vec<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub alone_since: Option<i64>,
    #[serde(default)]
    pub solo_timeout_ms: i64,
    #[serde(default)]
    pub connected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_state_reads_null_strings_as_no_channel() {
        let state: VoiceState = serde_json::from_value(serde_json::json!({
            "userId": "1",
            "spaceId": null,
            "channelId": "null",
            "selfMute": true,
            "selfDeaf": false,
            "spaceMute": false,
            "spaceDeaf": false,
            "sessionId": "session",
            "updatedAt": 10,
            "joinedAt": 5,
            "client": "minecraft"
        }))
        .unwrap();
        assert_eq!(state.channel_id, None);
        assert_eq!(state.space_id, None);
        assert!(state.self_mute);
        assert!(state.is_minecraft());
    }

    #[test]
    fn call_parses_status_and_defaults() {
        let call: ApiCall = serde_json::from_value(serde_json::json!({
            "id": "9",
            "channelId": "2",
            "initiatorId": "1",
            "status": "ringing",
            "ringing": ["3"],
            "createdAt": 100,
            "aloneSince": null,
            "soloTimeoutMs": 180000
        }))
        .unwrap();
        assert_eq!(call.status, CallStatus::Ringing);
        assert_eq!(call.ringing, vec!["3".to_owned()]);
        assert!(call.accepted.is_empty());
        assert_eq!(call.alone_since, None);
    }
}
