mod cache;
mod chat;
mod feed;
mod inventory;
mod inventory_edits;
mod players;
mod settings;

use anyhow::Result;
use serde::Deserialize;
use serde_json::Value;

pub use cache::{BridgeCachePatch, bridge_cache_patches};
pub use chat::{BRIDGE_PENDING_AUTHOR, BridgeChat, QueuedBridgeSend};
pub use feed::{
    ACTIVITY_COLLAPSE_THRESHOLD, ACTIVITY_SUMMARY_NAME_LIMIT, ActivityFamily, BridgeFeedRow,
    activity_players, bridge_author_key, build_feed_rows, local_time, row_splice,
    should_start_bridge_group, split_event_label,
};
pub use inventory::{
    ARMOR_SLOTS, ArmorTrim, BLOCK_CUBE_SIZE, BlockFaces, BridgeInventory, ICON_RENDER_SCALE,
    ITEM_ICON_SIZE, InventorySlot, SlotIconPixels, armor_pieces_json, block_cube_bounds,
    fetch_block_faces, item_name, load_slot_icon, merge_inventory, minecraft_skin_url,
    render_block_cube, upscale_pixelated,
};
pub use inventory_edits::{
    InventoryEdit, InventoryEditAck, InventoryEditOp, InventoryEditStatus, InventoryEditsState,
    InventoryProjection, MAX_STACK_AMOUNT, SlotContainer, SlotRef, apply_edit_updates,
    clamp_stack_amount, is_valid_item_id, normalize_item_id, project_inventory,
};
pub use players::{
    BridgeKnownPlayer, BridgeKnownPlayers, BridgeKnownPlayersPage, BridgePlayerRow,
    KNOWN_PLAYERS_PAGE_SIZE, TpsLevel, bridge_server_label, build_player_rows, tps_level,
};
pub use settings::{
    BAN_COMMAND_MAX, BRIDGE_MEMBERS_PAGE_SIZE, BRIDGE_SERVER_NAME_MAX, BridgeBanAdmin,
    BridgeBanRow, BridgeBans, BridgeDiscordBinding, BridgeMemberRow, BridgeMembers,
    BridgeMembersPage, BridgeServerSettings, BridgeServerSettingsPatch, BridgeSettingsServer,
    BridgeToken, BridgeVoiceBinding, CreatedBridge, DEFAULT_VOICE_ROOM, DiscordBridgeStatus,
    LinkCodeResult, MinecraftLink, ModerationResult, ModerationResults, PlayerModerationAction,
    PluginConfig, RedeemLinkResult, RotatedBridgeToken, SpaceBridgeDetail, ban_command_error,
    is_discord_snowflake, link_code_command, plugin_config_template_yaml, plugin_config_yaml,
    sanitize_server_id, setup_code_command, strip_whitespace, voice_room_label,
};

pub const BRIDGE_HISTORY_LIMIT: usize = 100;
pub const BRIDGE_OLDER_PAGE_SIZE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BridgeFeedSource {
    Minecraft,
    Discord,
    App,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeFeedKind {
    #[default]
    Chat,
    Join,
    Leave,
    VoiceJoin,
    VoiceLeave,
    Death,
    Advancement,
    Prison,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgePrisonMilestone {
    Prestige,
    Rank,
    Enchant,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BridgePrisonDetails {
    #[serde(rename = "type")]
    pub milestone: BridgePrisonMilestone,
    #[serde(default)]
    pub prestige: Option<u32>,
    #[serde(default)]
    pub rank: Option<String>,
    #[serde(default)]
    pub enchant: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BridgeAdvancementDetails {
    pub title: String,
    pub description: String,
    pub frame: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeLinkedUser {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeFeedEntry {
    pub id: String,
    pub bridge_id: String,
    pub server_id: String,
    pub source: BridgeFeedSource,
    #[serde(default)]
    pub kind: BridgeFeedKind,
    pub name: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub advancement: Option<BridgeAdvancementDetails>,
    #[serde(default)]
    pub prison: Option<BridgePrisonDetails>,
    #[serde(default)]
    pub linked_user: Option<BridgeLinkedUser>,
    pub at: String,
    #[serde(skip)]
    pub pending: bool,
    #[serde(skip)]
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeOnlinePlayer {
    pub uuid: String,
    pub name: String,
    pub server_id: String,
    #[serde(default)]
    pub linked_user: Option<BridgeLinkedUser>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgeUnreadState {
    pub last_message_id: Option<String>,
    pub last_acked_id: Option<String>,
    pub unread: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BridgeRole {
    Admin,
    Member,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeSummary {
    pub id: String,
    pub space_id: String,
    pub name: String,
    pub status: i64,
    #[serde(default)]
    pub last_message_id: Option<String>,
    #[serde(default)]
    pub role: Option<BridgeRole>,
    #[serde(default)]
    pub hub_connected: bool,
    #[serde(default)]
    pub online_count: usize,
    #[serde(default)]
    pub last_acked_id: Option<String>,
    #[serde(default)]
    pub unread: bool,
}

impl BridgeSummary {
    pub fn unread_state(&self) -> BridgeUnreadState {
        BridgeUnreadState {
            last_message_id: self.last_message_id.clone(),
            last_acked_id: self.last_acked_id.clone(),
            unread: self.unread,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeServerStatus {
    pub server_id: String,
    pub tps: f64,
    pub mspt: f64,
    pub max_players: u32,
    pub version: String,
    pub motd: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeServer {
    pub id: String,
    pub server_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeDetail {
    #[serde(flatten)]
    pub bridge: BridgeSummary,
    #[serde(default)]
    pub connected_servers: Vec<String>,
    #[serde(default)]
    pub server_statuses: Vec<BridgeServerStatus>,
    #[serde(default)]
    pub moderation_servers: Vec<String>,
    #[serde(default)]
    pub online_players: Vec<BridgeOnlinePlayer>,
    #[serde(default)]
    pub servers: Vec<BridgeServer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeAck {
    pub bridge_id: String,
    pub last_acked_id: String,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgePresencePayload {
    bridge_id: String,
    players: Vec<BridgeOnlinePlayer>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeChatEvent {
    Entry(Box<BridgeFeedEntry>),
    Presence {
        bridge_id: String,
        players: Vec<BridgeOnlinePlayer>,
    },
    Removed {
        bridge_id: String,
    },
    Acked {
        bridge_id: String,
        last_acked_id: String,
    },
}

pub fn minecraft_avatar_url(uuid: &str) -> String {
    let id = uuid.trim().to_lowercase().replace('-', "");
    format!("https://minotar.net/cube/{id}/128.png")
}

pub fn is_bridge_dispatch(name: &str) -> bool {
    name.starts_with("BRIDGE_")
}

impl BridgeChatEvent {
    pub fn parse(name: &str, data: &Value) -> Result<Option<Self>> {
        let kind = match name {
            "BRIDGE_CHAT" => Some(BridgeFeedKind::Chat),
            "BRIDGE_JOIN" => Some(BridgeFeedKind::Join),
            "BRIDGE_LEAVE" => Some(BridgeFeedKind::Leave),
            "BRIDGE_VOICE_JOIN" => Some(BridgeFeedKind::VoiceJoin),
            "BRIDGE_VOICE_LEAVE" => Some(BridgeFeedKind::VoiceLeave),
            "BRIDGE_GAME_EVENT" => None,
            "BRIDGE_PRESENCE" => {
                let payload: BridgePresencePayload = serde_json::from_value(data.clone())?;
                return Ok(Some(Self::Presence {
                    bridge_id: payload.bridge_id,
                    players: payload.players,
                }));
            }
            "BRIDGE_MEMBER_REMOVE" => {
                return Ok(bridge_id_of(data).map(|bridge_id| Self::Removed { bridge_id }));
            }
            "BRIDGE_ACK" => {
                return Ok(bridge_id_of(data)
                    .zip(data.get("lastAckedId").and_then(Value::as_str))
                    .map(|(bridge_id, last_acked_id)| Self::Acked {
                        bridge_id,
                        last_acked_id: last_acked_id.to_owned(),
                    }));
            }
            _ => return Ok(None),
        };
        let mut entry: BridgeFeedEntry = serde_json::from_value(data.clone())?;
        if let Some(kind) = kind {
            entry.kind = kind;
        }
        if matches!(
            entry.kind,
            BridgeFeedKind::VoiceJoin | BridgeFeedKind::VoiceLeave
        ) {
            entry.content = data
                .get("channelName")
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        Ok(Some(Self::Entry(Box::new(entry))))
    }
}

fn bridge_id_of(data: &Value) -> Option<String> {
    data.get("bridgeId")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player_payload() -> Value {
        json!({
            "id": "minecraft:1",
            "bridgeId": "10",
            "serverId": "survival",
            "source": "minecraft",
            "name": "Steve",
            "uuid": "uuid-1",
            "at": "2026-11-24T10:00:00.000Z"
        })
    }

    fn parsed_entry(name: &str, data: &Value) -> BridgeFeedEntry {
        match BridgeChatEvent::parse(name, data).unwrap() {
            Some(BridgeChatEvent::Entry(entry)) => *entry,
            other => panic!("expected an entry, got {other:?}"),
        }
    }

    #[test]
    fn chat_dispatch_becomes_a_chat_entry() {
        let mut data = player_payload();
        data["content"] = json!("hello");
        let entry = parsed_entry("BRIDGE_CHAT", &data);
        assert_eq!(entry.kind, BridgeFeedKind::Chat);
        assert_eq!(entry.content.as_deref(), Some("hello"));
        assert_eq!(entry.source, BridgeFeedSource::Minecraft);
        assert!(!entry.pending);
    }

    #[test]
    fn join_and_leave_take_their_kind_from_the_event_name() {
        let data = player_payload();
        assert_eq!(
            parsed_entry("BRIDGE_JOIN", &data).kind,
            BridgeFeedKind::Join
        );
        assert_eq!(
            parsed_entry("BRIDGE_LEAVE", &data).kind,
            BridgeFeedKind::Leave
        );
    }

    #[test]
    fn voice_events_use_the_channel_name_as_content() {
        let mut data = player_payload();
        data["channelName"] = json!("Lobby");
        let entry = parsed_entry("BRIDGE_VOICE_JOIN", &data);
        assert_eq!(entry.kind, BridgeFeedKind::VoiceJoin);
        assert_eq!(entry.content.as_deref(), Some("Lobby"));
    }

    #[test]
    fn game_events_keep_their_own_kind_and_advancement() {
        let mut data = player_payload();
        data["kind"] = json!("advancement");
        data["content"] = json!("Steve made the advancement [Stone Age]");
        data["advancement"] = json!({
            "title": "Stone Age",
            "description": "Mine Stone with your new Pickaxe",
            "frame": "task"
        });
        let entry = parsed_entry("BRIDGE_GAME_EVENT", &data);
        assert_eq!(entry.kind, BridgeFeedKind::Advancement);
        assert_eq!(
            entry.advancement.map(|advancement| advancement.title),
            Some("Stone Age".to_owned())
        );
    }

    #[test]
    fn prison_events_keep_their_milestone() {
        let mut data = player_payload();
        data["kind"] = json!("prison");
        data["content"] = json!("Steve reached [Prestige 10]");
        data["prison"] = json!({ "type": "prestige", "prestige": 10 });
        let entry = parsed_entry("BRIDGE_GAME_EVENT", &data);
        assert_eq!(entry.kind, BridgeFeedKind::Prison);
        let prison = entry.prison.expect("prison details");
        assert_eq!(prison.milestone, BridgePrisonMilestone::Prestige);
        assert_eq!(prison.prestige, Some(10));
    }

    #[test]
    fn presence_and_member_remove_parse() {
        let presence = json!({
            "bridgeId": "10",
            "players": [{ "uuid": "uuid-1", "name": "Steve", "serverId": "survival" }]
        });
        let Some(BridgeChatEvent::Presence { bridge_id, players }) =
            BridgeChatEvent::parse("BRIDGE_PRESENCE", &presence).unwrap()
        else {
            panic!("expected presence");
        };
        assert_eq!(bridge_id, "10");
        assert_eq!(players.len(), 1);

        assert_eq!(
            BridgeChatEvent::parse("BRIDGE_MEMBER_REMOVE", &json!({ "bridgeId": "10" })).unwrap(),
            Some(BridgeChatEvent::Removed {
                bridge_id: "10".to_owned()
            })
        );
        assert_eq!(
            BridgeChatEvent::parse("BRIDGE_UPDATE", &json!({})).unwrap(),
            None
        );
    }

    #[test]
    fn minecraft_avatar_url_strips_dashes_and_case() {
        assert_eq!(
            minecraft_avatar_url(" 069A79F4-44E9-4726-A5BE-FCA90E38AAF5 "),
            "https://minotar.net/cube/069a79f444e94726a5befca90e38aaf5/128.png"
        );
    }

    #[test]
    fn detail_flattens_the_bridge_fields() {
        let detail: BridgeDetail = serde_json::from_value(json!({
            "id": "10",
            "spaceId": "20",
            "name": "Survival",
            "status": 0,
            "lastMessageId": null,
            "role": "admin",
            "lastAckedId": null,
            "unread": false,
            "createdAt": "2026-11-01T00:00:00.000Z",
            "hubConnected": true,
            "connectedServers": ["survival"],
            "serverStatuses": [],
            "moderationServers": [],
            "onlinePlayers": [{ "uuid": "uuid-1", "name": "Steve", "serverId": "survival", "linkedUser": null }],
            "servers": [{ "id": "1", "serverId": "survival", "displayName": null, "lastSeenAt": null }],
            "discordBindings": [],
            "voiceBindings": [],
            "tokens": []
        }))
        .unwrap();
        assert_eq!(detail.bridge.role, Some(BridgeRole::Admin));
        assert!(detail.bridge.hub_connected);
        assert_eq!(detail.online_players.len(), 1);
    }
}
