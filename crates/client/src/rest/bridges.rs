use anyhow::Result;

use super::{RestClient, ensure_success, read_json};
use crate::bridges::{
    BRIDGE_MEMBERS_PAGE_SIZE, BridgeAck, BridgeBans, BridgeDetail, BridgeFeedEntry,
    BridgeInventory, BridgeKnownPlayersPage, BridgeMembersPage, BridgeSummary, CreatedBridge,
    DiscordBridgeStatus, KNOWN_PLAYERS_PAGE_SIZE, LinkCodeResult, MinecraftLink, ModerationResults,
    PlayerModerationAction, RedeemLinkResult, RotatedBridgeToken, SpaceBridgeDetail,
};

impl RestClient {
    pub async fn my_bridges(&self) -> Result<Vec<BridgeSummary>> {
        let response = self
            .http
            .get(format!("{}/@me/bridges", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn bridge(&self, bridge_id: &str) -> Result<BridgeDetail> {
        let response = self
            .http
            .get(format!("{}/@me/bridges/{bridge_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn bridge_messages(
        &self,
        bridge_id: &str,
        limit: usize,
        before: Option<&str>,
    ) -> Result<Vec<BridgeFeedEntry>> {
        let mut params: Vec<(&str, String)> = vec![("limit", limit.to_string())];
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/@me/bridges/{bridge_id}/messages", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn known_bridge_players(
        &self,
        space_id: &str,
        offset: usize,
        search: &str,
    ) -> Result<BridgeKnownPlayersPage> {
        let mut params: Vec<(&str, String)> = vec![
            ("offline", "true".to_owned()),
            ("limit", KNOWN_PLAYERS_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        if !search.is_empty() {
            params.push(("q", search.to_owned()));
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/spaces/{space_id}/bridge/inventories", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn ack_bridge(&self, bridge_id: &str, last_acked_id: &str) -> Result<BridgeAck> {
        let response = self
            .http
            .post(format!("{}/@me/bridges/{bridge_id}/ack", self.base_url))
            .json(&serde_json::json!({ "lastAckedId": last_acked_id }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn send_bridge_chat(
        &self,
        bridge_id: &str,
        content: &str,
    ) -> Result<BridgeFeedEntry> {
        let response = self
            .http
            .post(format!("{}/@me/bridges/{bridge_id}/chat", self.base_url))
            .json(&serde_json::json!({ "content": content }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_bridge(&self, space_id: &str) -> Result<SpaceBridgeDetail> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/bridge", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_space_bridge(
        &self,
        space_id: &str,
        name: &str,
        server_id: &str,
    ) -> Result<CreatedBridge> {
        let response = self
            .http
            .post(format!("{}/spaces/{space_id}/bridge", self.base_url))
            .json(&serde_json::json!({ "name": name, "serverId": server_id }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn rename_space_bridge(&self, space_id: &str, name: &str) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}/bridge", self.base_url))
            .json(&serde_json::json!({ "name": name }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn set_space_bridge_status(&self, space_id: &str, status: i64) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}/bridge", self.base_url))
            .json(&serde_json::json!({ "status": status }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_space_bridge(&self, space_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/spaces/{space_id}/bridge", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn rename_bridge_server(
        &self,
        space_id: &str,
        server_id: &str,
        display_name: &str,
    ) -> Result<()> {
        let mut url = reqwest::Url::parse(&format!(
            "{}/spaces/{space_id}/bridge/servers",
            self.base_url
        ))?;
        url.path_segments_mut()
            .map_err(|()| anyhow::anyhow!("invalid bridge url"))?
            .push(server_id);
        let response = self
            .http
            .patch(url)
            .json(&serde_json::json!({ "displayName": display_name }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn rotate_bridge_token(
        &self,
        space_id: &str,
        server_id: Option<&str>,
    ) -> Result<RotatedBridgeToken> {
        let response = self
            .http
            .post(format!("{}/spaces/{space_id}/bridge/token", self.base_url))
            .json(&match server_id {
                Some(server_id) => serde_json::json!({ "serverId": server_id }),
                None => serde_json::json!({}),
            })
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_bridge_members(
        &self,
        space_id: &str,
        offset: usize,
        search: &str,
    ) -> Result<BridgeMembersPage> {
        let mut params: Vec<(&str, String)> = vec![
            ("offset", offset.to_string()),
            ("limit", BRIDGE_MEMBERS_PAGE_SIZE.to_string()),
        ];
        if !search.is_empty() {
            params.push(("q", search.to_owned()));
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/spaces/{space_id}/bridge/members", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn leave_bridge(&self, bridge_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/bridges/{bridge_id}/members/@me",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn minecraft_link(&self) -> Result<Option<MinecraftLink>> {
        let response = self
            .http
            .get(format!("{}/@me/bridges/link", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn bind_bridge_discord(
        &self,
        space_id: &str,
        server_id: &str,
        guild_id: &str,
        channel_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/bridge/discord",
                self.base_url
            ))
            .json(&serde_json::json!({
                "serverId": server_id,
                "guildId": guild_id,
                "channelId": channel_id,
            }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn unbind_bridge_discord(&self, space_id: &str, binding_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/bridge/discord/{binding_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn bridge_discord_status(&self) -> Result<DiscordBridgeStatus> {
        let response = self
            .http
            .get(format!("{}/@me/bridges/discord/status", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn bind_bridge_voice(
        &self,
        space_id: &str,
        server_id: &str,
        name: &str,
        voice_space_id: &str,
        channel_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .put(format!("{}/spaces/{space_id}/bridge/voice", self.base_url))
            .json(&serde_json::json!({
                "serverId": server_id,
                "name": name,
                "spaceId": voice_space_id,
                "channelId": channel_id,
            }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn unbind_bridge_voice(&self, space_id: &str, binding_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/bridge/voice/{binding_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_link_code(&self, bridge_id: Option<&str>) -> Result<LinkCodeResult> {
        let response = self
            .http
            .post(format!("{}/@me/bridges/link/code", self.base_url))
            .json(&match bridge_id {
                Some(bridge_id) => serde_json::json!({ "bridgeId": bridge_id }),
                None => serde_json::json!({}),
            })
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn redeem_link_code(&self, code: &str) -> Result<RedeemLinkResult> {
        let response = self
            .http
            .post(format!("{}/@me/bridges/link/redeem", self.base_url))
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unlink_minecraft(&self) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/bridges/link", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn bridge_bans(&self, space_id: &str) -> Result<BridgeBans> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/bridge/bans", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn moderate_bridge_player(
        &self,
        space_id: &str,
        minecraft_uuid: &str,
        action: PlayerModerationAction,
        reason: Option<&str>,
    ) -> Result<ModerationResults> {
        let response = self
            .http
            .post(format!(
                "{}/spaces/{space_id}/bridge/players/{minecraft_uuid}/{}",
                self.base_url,
                action.path()
            ))
            .json(&match reason {
                Some(reason) => serde_json::json!({ "reason": reason }),
                None => serde_json::json!({}),
            })
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unban_bridge_player(
        &self,
        space_id: &str,
        minecraft_uuid: &str,
    ) -> Result<ModerationResults> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/bridge/players/{minecraft_uuid}/ban",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn my_bridge_inventories(&self, bridge_id: &str) -> Result<Vec<BridgeInventory>> {
        let response = self
            .http
            .get(format!(
                "{}/@me/bridges/{bridge_id}/inventories/@me",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn player_bridge_inventories(
        &self,
        space_id: &str,
        minecraft_uuid: &str,
    ) -> Result<Vec<BridgeInventory>> {
        let response = self
            .http
            .get(format!(
                "{}/spaces/{space_id}/bridge/inventories/{minecraft_uuid}",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_player_inventories(
        &self,
        space_id: &str,
        minecraft_uuid: &str,
    ) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/bridge/inventories/{minecraft_uuid}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }
}
