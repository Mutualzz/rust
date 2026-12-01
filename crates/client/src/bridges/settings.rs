use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{BridgeRole, BridgeSummary};

pub const BRIDGE_MEMBERS_PAGE_SIZE: usize = 30;
pub const BRIDGE_SERVER_NAME_MAX: usize = 64;
pub const DEFAULT_VOICE_ROOM: &str = "default";
pub const BAN_COMMAND_MAX: usize = 200;

static BAN_COMMAND_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:[a-z0-9_.-]+:)?(?:ban|tempban|pardon|unban|ipban|banip|ban-ip|tempbanip|pardon-ip|unbanip|ipunban)(?:\s|$)",
    )
    .expect("ban command pattern is valid")
});

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeServerSettings {
    pub inventory_sync: bool,
    pub remote_moderation: bool,
    pub remote_inventory_edit: bool,
    pub ban_command: String,
    pub unban_command: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeServerSettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory_sync: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_moderation: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_inventory_edit: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ban_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unban_command: Option<String>,
}

impl BridgeServerSettingsPatch {
    pub fn apply(&self, settings: &BridgeServerSettings) -> BridgeServerSettings {
        BridgeServerSettings {
            inventory_sync: self.inventory_sync.unwrap_or(settings.inventory_sync),
            remote_moderation: self.remote_moderation.unwrap_or(settings.remote_moderation),
            remote_inventory_edit: self
                .remote_inventory_edit
                .unwrap_or(settings.remote_inventory_edit),
            ban_command: self
                .ban_command
                .clone()
                .unwrap_or_else(|| settings.ban_command.clone()),
            unban_command: self
                .unban_command
                .clone()
                .unwrap_or_else(|| settings.unban_command.clone()),
        }
    }
}

pub fn ban_command_error(command: &str) -> Option<&'static str> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Some("Too small: expected string to have >=1 characters");
    }
    if trimmed.chars().count() > BAN_COMMAND_MAX {
        return Some("Too big: expected string to have <=200 characters");
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || character == '§')
    {
        return Some("The command can't contain control characters or §");
    }
    if !trimmed.contains("{name}") {
        return Some("The command must contain {name}");
    }
    if !BAN_COMMAND_PATTERN.is_match(trimmed) {
        return Some("The command must start with a ban or unban command");
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeSettingsServer {
    pub id: String,
    pub server_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub own_token: bool,
    #[serde(default)]
    pub settings: Option<BridgeServerSettings>,
}

impl BridgeSettingsServer {
    pub fn label(&self) -> String {
        self.display_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.server_id)
            .to_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeDiscordBinding {
    pub id: String,
    pub server_id: String,
    pub guild_id: String,
    pub channel_id: String,
    #[serde(default)]
    pub guild_name: Option<String>,
    #[serde(default)]
    pub channel_name: Option<String>,
    #[serde(default)]
    pub has_webhook: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeVoiceBinding {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub space_id: String,
    pub channel_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeToken {
    pub id: String,
    pub name: String,
    pub token_prefix: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceBridgeDetail {
    #[serde(flatten)]
    pub bridge: BridgeSummary,
    #[serde(default)]
    pub connected_servers: Vec<String>,
    #[serde(default)]
    pub servers: Vec<BridgeSettingsServer>,
    #[serde(default)]
    pub discord_bindings: Vec<BridgeDiscordBinding>,
    #[serde(default)]
    pub voice_bindings: Vec<BridgeVoiceBinding>,
    #[serde(default)]
    pub tokens: Vec<BridgeToken>,
}

impl SpaceBridgeDetail {
    pub fn server(&self, server_id: &str) -> Option<&BridgeSettingsServer> {
        self.servers
            .iter()
            .find(|server| server.server_id == server_id)
    }

    pub fn server_label(&self, server_id: &str) -> String {
        self.server(server_id)
            .map(BridgeSettingsServer::label)
            .unwrap_or_else(|| server_id.to_owned())
    }

    pub fn is_server_online(&self, server_id: &str) -> bool {
        self.connected_servers
            .iter()
            .any(|connected| connected == server_id)
    }

    pub fn discord_binding_for(&self, server_id: &str) -> Option<&BridgeDiscordBinding> {
        self.discord_bindings
            .iter()
            .find(|binding| binding.server_id == server_id)
    }

    pub fn voice_bindings_for(&self, server_id: &str) -> Vec<&BridgeVoiceBinding> {
        self.voice_bindings
            .iter()
            .filter(|binding| binding.server_id == server_id)
            .collect()
    }

    pub fn known_server_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        let candidates = self
            .servers
            .iter()
            .map(|server| &server.server_id)
            .chain(self.connected_servers.iter())
            .chain(
                self.discord_bindings
                    .iter()
                    .map(|binding| &binding.server_id),
            )
            .chain(self.voice_bindings.iter().map(|binding| &binding.server_id));
        for id in candidates {
            if !id.is_empty() && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginConfig {
    pub hub_url: String,
    pub token: String,
    pub server_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedBridge {
    pub id: String,
    pub name: String,
    pub plugin_config: PluginConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotatedBridgeToken {
    pub plugin_config: PluginConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeMemberRow {
    pub user_id: String,
    pub role: BridgeRole,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub minecraft_uuid: Option<String>,
    #[serde(default)]
    pub minecraft_name: Option<String>,
}

impl BridgeMemberRow {
    pub fn display_name(&self) -> String {
        self.global_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .or_else(|| (!self.username.is_empty()).then(|| self.username.clone()))
            .or_else(|| self.minecraft_name.clone())
            .unwrap_or_else(|| self.user_id.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeMembersPage {
    pub members: Vec<BridgeMemberRow>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgeMembers {
    pub pages: Vec<BridgeMembersPage>,
}

impl BridgeMembers {
    pub fn next_offset(&self) -> Option<usize> {
        self.pages
            .last()
            .filter(|page| page.has_more)
            .map(|_page| self.pages.len() * BRIDGE_MEMBERS_PAGE_SIZE)
    }

    pub fn members(&self) -> impl Iterator<Item = &BridgeMemberRow> {
        self.pages.iter().flat_map(|page| page.members.iter())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftLink {
    pub minecraft_uuid: String,
    pub minecraft_name: String,
    #[serde(default)]
    pub discord_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordBridgeStatus {
    #[serde(default)]
    pub bot_invite_url: Option<String>,
}

fn digit_count_between(value: &str, min: usize, max: usize) -> bool {
    let trimmed = value.trim();
    (min..=max).contains(&trimmed.len())
        && trimmed.chars().all(|character| character.is_ascii_digit())
}

pub fn is_discord_snowflake(value: &str) -> bool {
    digit_count_between(value, 17, 20)
}

pub fn strip_whitespace(value: &str) -> String {
    value
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCodeResult {
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedeemLinkResult {
    #[serde(default)]
    pub joined_count: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerModerationAction {
    Kick,
    Ban,
}

impl PlayerModerationAction {
    pub fn path(self) -> &'static str {
        match self {
            PlayerModerationAction::Kick => "kick",
            PlayerModerationAction::Ban => "ban",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationResult {
    pub server_id: String,
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModerationResults {
    pub results: Vec<ModerationResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeBanAdmin {
    pub id: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub global_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeBanRow {
    pub minecraft_uuid: String,
    pub minecraft_name: String,
    #[serde(default)]
    pub reason: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub banned_by: Option<BridgeBanAdmin>,
}

impl BridgeBanRow {
    pub fn banned_by_name(&self) -> Option<String> {
        let admin = self.banned_by.as_ref()?;
        admin
            .global_name
            .clone()
            .filter(|name| !name.is_empty())
            .or_else(|| admin.username.clone().filter(|name| !name.is_empty()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BridgeBans {
    pub bans: Vec<BridgeBanRow>,
}

pub fn link_code_command(code: &str) -> String {
    format!("/mzlink {code}")
}

pub fn setup_code_command(code: &str) -> String {
    format!("/mzsetup {code}")
}

pub fn sanitize_server_id(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || *character == '_'
                || *character == '-'
        })
        .collect()
}

pub fn plugin_config_yaml(config: &PluginConfig) -> String {
    format!(
        "hubUrl: {}\ntoken: {}\nserverId: {}\n",
        config.hub_url, config.token, config.server_id
    )
}

pub fn plugin_config_template_yaml(server_id: &str) -> String {
    let server_id = if server_id.is_empty() {
        "my-server"
    } else {
        server_id
    };
    format!("hubUrl: ws://localhost:3015\ntoken: YOUR_TOKEN_HERE\nserverId: {server_id}\n")
}

pub fn voice_room_label(name: &str, channel: &str) -> String {
    if name == DEFAULT_VOICE_ROOM {
        format!("#{channel}")
    } else {
        format!("{name} → #{channel}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn detail(id: &str) -> SpaceBridgeDetail {
        serde_json::from_value(json!({
            "id": id,
            "spaceId": "space",
            "name": "Survival",
            "status": 0,
            "role": "admin",
            "createdAt": "2026-11-24T10:00:00.000Z",
            "hubConnected": true,
            "connectedServers": ["lobby", "survival"],
            "servers": [{ "id": "1", "serverId": "survival", "displayName": " Main ", "lastSeenAt": null }],
            "discordBindings": [{ "id": "2", "serverId": "creative", "guildId": "g", "channelId": "c", "hasWebhook": true }],
            "voiceBindings": [
                { "id": "4", "serverId": "survival", "name": "default", "spaceId": "s", "channelId": "v1" },
                { "id": "5", "serverId": "lobby", "name": "pvp", "spaceId": "s", "channelId": "v2" }
            ],
            "tokens": [{ "id": "3", "name": "default", "tokenPrefix": "abc", "lastUsedAt": null, "createdAt": "2026-11-24T10:00:00.000Z" }]
        }))
        .unwrap()
    }

    #[test]
    fn setup_command_matches_the_plugin_command() {
        assert_eq!(setup_code_command("ABC234"), "/mzsetup ABC234");
    }

    #[test]
    fn discord_snowflake_checks_match_electron() {
        assert!(is_discord_snowflake(" 123456789012345678 "));
        assert!(!is_discord_snowflake("1234567890123456"));
        assert_eq!(strip_whitespace(" 12 34	5 "), "12345");
    }

    #[test]
    fn server_ids_are_sanitized_like_electron() {
        assert_eq!(sanitize_server_id("My Server_1-ß!"), "myserver_1-");
    }

    #[test]
    fn detail_parses_and_collects_known_servers_once() {
        let bridge = detail("1");
        assert_eq!(
            bridge.known_server_ids(),
            vec!["survival", "lobby", "creative"]
        );
        assert_eq!(bridge.server_label("survival"), "Main");
        assert_eq!(bridge.server_label("lobby"), "lobby");
        assert_eq!(bridge.tokens.len(), 1);
    }

    #[test]
    fn bindings_and_status_are_looked_up_per_server() {
        let bridge = detail("1");
        assert!(bridge.is_server_online("lobby"));
        assert!(!bridge.is_server_online("creative"));
        assert_eq!(bridge.discord_binding_for("creative").unwrap().id, "2");
        assert!(bridge.discord_binding_for("survival").is_none());
        let lobby_rooms = bridge.voice_bindings_for("lobby");
        assert_eq!(lobby_rooms.len(), 1);
        assert_eq!(lobby_rooms[0].name, "pvp");
        assert!(bridge.server("lobby").is_none());
    }

    #[test]
    fn voice_room_label_hides_the_default_room_name() {
        assert_eq!(voice_room_label("default", "general"), "#general");
        assert_eq!(voice_room_label("pvp", "arena"), "pvp → #arena");
    }

    #[test]
    fn plugin_yaml_matches_the_electron_template() {
        assert_eq!(
            plugin_config_template_yaml(""),
            "hubUrl: ws://localhost:3015\ntoken: YOUR_TOKEN_HERE\nserverId: my-server\n"
        );
        let config = PluginConfig {
            hub_url: "wss://hub".to_owned(),
            token: "secret".to_owned(),
            server_id: "survival".to_owned(),
        };
        assert_eq!(
            plugin_config_yaml(&config),
            "hubUrl: wss://hub\ntoken: secret\nserverId: survival\n"
        );
    }

    #[test]
    fn member_display_name_falls_back_in_order() {
        let mut member = BridgeMemberRow {
            user_id: "1".to_owned(),
            role: BridgeRole::Member,
            username: String::new(),
            global_name: Some("  ".to_owned()),
            avatar: None,
            online: false,
            minecraft_uuid: None,
            minecraft_name: Some("Steve".to_owned()),
        };
        assert_eq!(member.display_name(), "Steve");
        member.username = "steve".to_owned();
        assert_eq!(member.display_name(), "steve");
    }

    #[test]
    fn ban_commands_follow_the_server_rules() {
        assert_eq!(ban_command_error("ban {name} {reason}"), None);
        assert_eq!(
            ban_command_error("litebans:tempban {name} 7d {reason}"),
            None
        );
        assert_eq!(ban_command_error("PARDON {name}"), None);
        assert_eq!(
            ban_command_error("op {name}"),
            Some("The command must start with a ban or unban command")
        );
        assert_eq!(
            ban_command_error("banana {name}"),
            Some("The command must start with a ban or unban command")
        );
        assert_eq!(
            ban_command_error("ban steve"),
            Some("The command must contain {name}")
        );
        assert_eq!(
            ban_command_error("ban {name} §c"),
            Some("The command can't contain control characters or §")
        );
    }

    #[test]
    fn settings_patch_only_sends_and_overrides_what_changed() {
        let settings = BridgeServerSettings {
            inventory_sync: true,
            remote_moderation: false,
            remote_inventory_edit: false,
            ban_command: "ban {name} {reason}".to_owned(),
            unban_command: "pardon {name}".to_owned(),
        };
        let patch = BridgeServerSettingsPatch {
            remote_moderation: Some(true),
            ..BridgeServerSettingsPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&patch).expect("patch serializes"),
            json!({ "remoteModeration": true })
        );
        let applied = patch.apply(&settings);
        assert!(applied.remote_moderation);
        assert!(applied.inventory_sync);
        assert_eq!(applied.ban_command, settings.ban_command);
    }

    #[test]
    fn server_settings_decode_from_the_bridge_detail() {
        let server: BridgeSettingsServer = serde_json::from_str(
            r#"{"id":"1","serverId":"survival","settings":{"inventorySync":true,"remoteModeration":false,"remoteInventoryEdit":true,"banCommand":"ban {name} {reason}","unbanCommand":"pardon {name}"}}"#,
        )
        .expect("server decodes");
        let settings = server.settings.expect("settings are present");
        assert!(settings.inventory_sync);
        assert!(settings.remote_inventory_edit);
        assert_eq!(settings.unban_command, "pardon {name}");
    }
}
