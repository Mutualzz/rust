use serde::Deserialize;
use serde_json::Value;

use super::{BridgeDetail, BridgeServerStatus, BridgeSummary, bridge_id_of};

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeCachePatch {
    HubConnected {
        bridge_id: String,
        connected: bool,
    },
    MemberAdded {
        bridge_id: String,
        name: Option<String>,
    },
    MemberRemoved {
        bridge_id: String,
    },
    PlayerLeft {
        bridge_id: String,
    },
    ServerStatus {
        bridge_id: String,
        server_id: String,
        status: Option<BridgeServerStatus>,
    },
    Updated {
        bridge_id: String,
        name: String,
        status: i64,
    },
    OnlineCount {
        bridge_id: String,
        count: usize,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerStatusPayload {
    bridge_id: String,
    server_id: String,
    #[serde(default)]
    status: Option<BridgeServerStatus>,
}

#[derive(Deserialize)]
struct UpdatePayload {
    id: String,
    name: String,
    status: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresenceCountPayload {
    bridge_id: String,
    players: Vec<Value>,
}

pub fn bridge_cache_patches(name: &str, data: &Value) -> Vec<BridgeCachePatch> {
    let bridge_id = bridge_id_of(data);
    match name {
        "BRIDGE_CHAT" | "BRIDGE_JOIN" | "BRIDGE_VOICE_JOIN" | "BRIDGE_VOICE_LEAVE"
        | "BRIDGE_GAME_EVENT" => bridge_id
            .map(|bridge_id| {
                vec![BridgeCachePatch::HubConnected {
                    bridge_id,
                    connected: true,
                }]
            })
            .unwrap_or_default(),
        "BRIDGE_LEAVE" => bridge_id
            .map(|bridge_id| {
                vec![
                    BridgeCachePatch::HubConnected {
                        bridge_id: bridge_id.clone(),
                        connected: true,
                    },
                    BridgeCachePatch::PlayerLeft { bridge_id },
                ]
            })
            .unwrap_or_default(),
        "BRIDGE_SERVERS_UPDATE" => bridge_id
            .zip(data.get("hubConnected").and_then(Value::as_bool))
            .map(|(bridge_id, connected)| {
                vec![BridgeCachePatch::HubConnected {
                    bridge_id,
                    connected,
                }]
            })
            .unwrap_or_default(),
        "BRIDGE_MEMBER_ADD" => bridge_id
            .map(|bridge_id| {
                vec![BridgeCachePatch::MemberAdded {
                    bridge_id,
                    name: data
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
                }]
            })
            .unwrap_or_default(),
        "BRIDGE_MEMBER_REMOVE" => bridge_id
            .map(|bridge_id| vec![BridgeCachePatch::MemberRemoved { bridge_id }])
            .unwrap_or_default(),
        "BRIDGE_SERVER_STATUS" => serde_json::from_value::<ServerStatusPayload>(data.clone())
            .map(|payload| {
                vec![BridgeCachePatch::ServerStatus {
                    bridge_id: payload.bridge_id,
                    server_id: payload.server_id,
                    status: payload.status,
                }]
            })
            .unwrap_or_default(),
        "BRIDGE_UPDATE" => serde_json::from_value::<UpdatePayload>(data.clone())
            .map(|payload| {
                vec![BridgeCachePatch::Updated {
                    bridge_id: payload.id,
                    name: payload.name,
                    status: payload.status,
                }]
            })
            .unwrap_or_default(),
        "BRIDGE_PRESENCE" => serde_json::from_value::<PresenceCountPayload>(data.clone())
            .map(|payload| {
                vec![BridgeCachePatch::OnlineCount {
                    bridge_id: payload.bridge_id,
                    count: payload.players.len(),
                }]
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

impl BridgeCachePatch {
    pub fn bridge_id(&self) -> &str {
        match self {
            Self::HubConnected { bridge_id, .. }
            | Self::MemberAdded { bridge_id, .. }
            | Self::MemberRemoved { bridge_id }
            | Self::PlayerLeft { bridge_id }
            | Self::ServerStatus { bridge_id, .. }
            | Self::Updated { bridge_id, .. }
            | Self::OnlineCount { bridge_id, .. } => bridge_id,
        }
    }

    pub fn apply_to_list(&self, bridges: &mut Vec<BridgeSummary>) {
        match self {
            Self::MemberRemoved { bridge_id } => {
                bridges.retain(|bridge| &bridge.id != bridge_id);
            }
            _ => {
                for bridge in bridges
                    .iter_mut()
                    .filter(|bridge| bridge.id == self.bridge_id())
                {
                    self.apply_to_bridge(bridge, true);
                }
            }
        }
    }

    pub fn apply_to_detail(&self, detail: &mut BridgeDetail) {
        if detail.bridge.id != self.bridge_id() {
            return;
        }
        if let Self::ServerStatus {
            server_id, status, ..
        } = self
        {
            detail
                .server_statuses
                .retain(|existing| &existing.server_id != server_id);
            if let Some(status) = status {
                detail.server_statuses.push(status.clone());
            }
            return;
        }
        self.apply_to_bridge(&mut detail.bridge, false);
    }

    fn apply_to_bridge(&self, bridge: &mut BridgeSummary, in_list: bool) {
        match self {
            Self::HubConnected { connected, .. } => bridge.hub_connected = *connected,
            Self::Updated { name, status, .. } => {
                bridge.name = name.clone();
                bridge.status = *status;
            }
            Self::OnlineCount { count, .. } if in_list => bridge.online_count = *count,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn summary(id: &str) -> BridgeSummary {
        BridgeSummary {
            id: id.to_owned(),
            space_id: "space".to_owned(),
            name: "Survival".to_owned(),
            status: 0,
            last_message_id: None,
            role: None,
            hub_connected: false,
            online_count: 0,
            last_acked_id: None,
            unread: false,
        }
    }

    fn detail(id: &str) -> BridgeDetail {
        BridgeDetail {
            bridge: summary(id),
            connected_servers: Vec::new(),
            server_statuses: Vec::new(),
            moderation_servers: Vec::new(),
            online_players: Vec::new(),
            servers: Vec::new(),
        }
    }

    fn status(server_id: &str, tps: f64) -> Value {
        json!({
            "serverId": server_id,
            "tps": tps,
            "mspt": 10.0,
            "maxPlayers": 20,
            "version": "1.21",
            "motd": "Hi",
            "updatedAt": "2026-11-24T10:00:00.000Z"
        })
    }

    #[test]
    fn feed_events_mark_the_hub_connected() {
        let patches = bridge_cache_patches("BRIDGE_CHAT", &json!({ "bridgeId": "1" }));
        let mut bridges = vec![summary("1"), summary("2")];
        for patch in &patches {
            patch.apply_to_list(&mut bridges);
        }
        assert!(bridges[0].hub_connected);
        assert!(!bridges[1].hub_connected);
    }

    #[test]
    fn servers_update_sets_the_hub_state_in_list_and_detail() {
        let mut bridges = vec![summary("1")];
        let mut bridge_detail = detail("1");
        for connected in [true, false] {
            for patch in bridge_cache_patches(
                "BRIDGE_SERVERS_UPDATE",
                &json!({ "bridgeId": "1", "spaceId": "space", "hubConnected": connected }),
            ) {
                patch.apply_to_list(&mut bridges);
                patch.apply_to_detail(&mut bridge_detail);
            }
            assert_eq!(bridges[0].hub_connected, connected);
            assert_eq!(bridge_detail.bridge.hub_connected, connected);
        }
        assert!(
            bridge_cache_patches("BRIDGE_SERVERS_UPDATE", &json!({ "bridgeId": "1" })).is_empty()
        );
    }

    #[test]
    fn leave_also_reports_the_player_left() {
        let patches = bridge_cache_patches("BRIDGE_LEAVE", &json!({ "bridgeId": "1" }));
        assert_eq!(patches.len(), 2);
        assert!(matches!(patches[1], BridgeCachePatch::PlayerLeft { .. }));
    }

    #[test]
    fn member_remove_drops_the_bridge_from_the_list() {
        let mut bridges = vec![summary("1"), summary("2")];
        for patch in bridge_cache_patches("BRIDGE_MEMBER_REMOVE", &json!({ "bridgeId": "1" })) {
            patch.apply_to_list(&mut bridges);
        }
        assert_eq!(bridges.len(), 1);
        assert_eq!(bridges[0].id, "2");
    }

    #[test]
    fn member_add_keeps_a_non_empty_name() {
        assert_eq!(
            bridge_cache_patches(
                "BRIDGE_MEMBER_ADD",
                &json!({ "bridgeId": "1", "name": "Survival" })
            ),
            vec![BridgeCachePatch::MemberAdded {
                bridge_id: "1".to_owned(),
                name: Some("Survival".to_owned()),
            }]
        );
    }

    #[test]
    fn update_renames_in_list_and_detail() {
        let patches = bridge_cache_patches(
            "BRIDGE_UPDATE",
            &json!({ "id": "1", "name": "Creative", "status": 1 }),
        );
        let mut bridges = vec![summary("1")];
        let mut bridge_detail = detail("1");
        for patch in &patches {
            patch.apply_to_list(&mut bridges);
            patch.apply_to_detail(&mut bridge_detail);
        }
        assert_eq!(bridges[0].name, "Creative");
        assert_eq!(bridge_detail.bridge.status, 1);
    }

    #[test]
    fn presence_sets_the_online_count_in_the_list_only() {
        let patches = bridge_cache_patches(
            "BRIDGE_PRESENCE",
            &json!({ "bridgeId": "1", "players": [{ "uuid": "a", "name": "A", "serverId": "s" }] }),
        );
        let mut bridges = vec![summary("1")];
        let mut bridge_detail = detail("1");
        for patch in &patches {
            patch.apply_to_list(&mut bridges);
            patch.apply_to_detail(&mut bridge_detail);
        }
        assert_eq!(bridges[0].online_count, 1);
        assert_eq!(bridge_detail.bridge.online_count, 0);
    }

    #[test]
    fn server_status_replaces_or_removes_one_server() {
        let mut bridge_detail = detail("1");
        for patch in bridge_cache_patches(
            "BRIDGE_SERVER_STATUS",
            &json!({ "bridgeId": "1", "serverId": "survival", "status": status("survival", 20.0) }),
        ) {
            patch.apply_to_detail(&mut bridge_detail);
        }
        for patch in bridge_cache_patches(
            "BRIDGE_SERVER_STATUS",
            &json!({ "bridgeId": "1", "serverId": "survival", "status": status("survival", 18.5) }),
        ) {
            patch.apply_to_detail(&mut bridge_detail);
        }
        assert_eq!(bridge_detail.server_statuses.len(), 1);
        assert_eq!(bridge_detail.server_statuses[0].tps, 18.5);

        for patch in bridge_cache_patches(
            "BRIDGE_SERVER_STATUS",
            &json!({ "bridgeId": "1", "serverId": "survival", "status": null }),
        ) {
            patch.apply_to_detail(&mut bridge_detail);
        }
        assert!(bridge_detail.server_statuses.is_empty());
    }
}
