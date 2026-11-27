use serde::Deserialize;

use super::{BridgeRole, BridgeSummary};

pub const BRIDGE_LIMIT: usize = 5;
pub const BRIDGE_MEMBERS_PAGE_SIZE: usize = 30;
pub const BRIDGE_SERVER_NAME_MAX: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeSettingsTab {
    Bridges,
    Discord,
    Voice,
    Link,
}

impl BridgeSettingsTab {
    pub const ALL: [BridgeSettingsTab; 4] = [
        BridgeSettingsTab::Bridges,
        BridgeSettingsTab::Discord,
        BridgeSettingsTab::Voice,
        BridgeSettingsTab::Link,
    ];

    pub fn key(self) -> &'static str {
        match self {
            BridgeSettingsTab::Bridges => "bridges",
            BridgeSettingsTab::Discord => "discord",
            BridgeSettingsTab::Voice => "voice",
            BridgeSettingsTab::Link => "link",
        }
    }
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
    pub fn is_member(&self) -> bool {
        self.bridge.role == Some(BridgeRole::Member)
    }

    pub fn server_label(&self, server_id: &str) -> String {
        self.servers
            .iter()
            .find(|server| server.server_id == server_id)
            .map(BridgeSettingsServer::label)
            .unwrap_or_else(|| server_id.to_owned())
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

pub fn looks_like_discord_snowflake(value: &str) -> bool {
    digit_count_between(value, 16, 22)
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

pub fn select_bridge<'list>(
    bridges: &'list [SpaceBridgeDetail],
    selected_id: Option<&str>,
) -> Option<&'list SpaceBridgeDetail> {
    selected_id
        .and_then(|selected_id| {
            bridges
                .iter()
                .find(|bridge| bridge.bridge.id == selected_id)
        })
        .or_else(|| bridges.first())
}

pub fn owned_bridge_count(bridges: &[SpaceBridgeDetail]) -> usize {
    bridges.iter().filter(|bridge| !bridge.is_member()).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn detail(id: &str, role: &str) -> SpaceBridgeDetail {
        serde_json::from_value(json!({
            "id": id,
            "spaceId": "space",
            "name": "Survival",
            "status": 0,
            "role": role,
            "createdAt": "2026-11-24T10:00:00.000Z",
            "hubConnected": true,
            "connectedServers": ["lobby", "survival"],
            "servers": [{ "id": "1", "serverId": "survival", "displayName": " Main ", "lastSeenAt": null }],
            "discordBindings": [{ "id": "2", "serverId": "creative", "guildId": "g", "channelId": "c", "hasWebhook": true }],
            "voiceBindings": [],
            "tokens": [{ "id": "3", "name": "default", "tokenPrefix": "abc", "lastUsedAt": null, "createdAt": "2026-11-24T10:00:00.000Z" }]
        }))
        .unwrap()
    }

    #[test]
    fn discord_snowflake_checks_match_electron() {
        assert!(is_discord_snowflake(" 123456789012345678 "));
        assert!(!is_discord_snowflake("1234567890123456"));
        assert!(looks_like_discord_snowflake("1234567890123456"));
        assert!(!looks_like_discord_snowflake("survival"));
        assert_eq!(strip_whitespace(" 12 34	5 "), "12345");
    }

    #[test]
    fn server_ids_are_sanitized_like_electron() {
        assert_eq!(sanitize_server_id("My Server_1-ß!"), "myserver_1-");
    }

    #[test]
    fn detail_parses_and_collects_known_servers_once() {
        let bridge = detail("1", "admin");
        assert_eq!(
            bridge.known_server_ids(),
            vec!["survival", "lobby", "creative"]
        );
        assert_eq!(bridge.server_label("survival"), "Main");
        assert_eq!(bridge.server_label("lobby"), "lobby");
        assert_eq!(bridge.tokens.len(), 1);
    }

    #[test]
    fn selection_falls_back_to_the_first_bridge() {
        let bridges = [detail("1", "admin"), detail("2", "member")];
        assert_eq!(select_bridge(&bridges, Some("2")).unwrap().bridge.id, "2");
        assert_eq!(select_bridge(&bridges, Some("9")).unwrap().bridge.id, "1");
        assert_eq!(owned_bridge_count(&bridges), 1);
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
}
