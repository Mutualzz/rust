use std::time::Duration;

use gpui::App;
use gpui::Task;
use mutualzz_client::RestClient;
use mutualzz_client::bridges::{
    BridgeCachePatch, BridgeDetail, BridgeInventory, BridgeSummary, InventoryEdit,
    InventoryEditAck, InventoryEditOp, InventoryEditsState, apply_edit_updates,
    bridge_cache_patches, merge_inventory,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_i18n::t_args;
use mutualzz_protocol::Opcode;

use crate::stores::{client_state_store, query_client};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgePairing {
    pub bridge_id: String,
    pub server_id: String,
    pub count: u64,
}

impl gpui::Global for BridgePairing {}

pub fn record_pairing(bridge_id: &str, server_id: &str, cx: &mut App) {
    let count = pairing_count(cx) + 1;
    cx.set_global(BridgePairing {
        bridge_id: bridge_id.to_owned(),
        server_id: server_id.to_owned(),
        count,
    });
    cx.refresh_windows();
}

pub fn pairing_count(cx: &App) -> u64 {
    cx.try_global::<BridgePairing>()
        .map_or(0, |pairing| pairing.count)
}

pub fn last_pairing(cx: &App) -> Option<&BridgePairing> {
    cx.try_global::<BridgePairing>()
}

pub fn bridges_key() -> QueryKey {
    QueryKey::new(["me", "bridges"])
}

pub fn ensure_bridges(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure_finished(
        &bridges_key(),
        QueryOptions {
            stale_time: Duration::MAX,
            gc_time: Duration::MAX,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            async move { rest.my_bridges().await }
        },
        |bridges: Vec<BridgeSummary>, cx| {
            if let Some(state) = client_state_store::get(cx) {
                state.update(cx, |state, cx| {
                    state.bridge_chat.set_unread_from_list(&bridges);
                    cx.notify();
                });
            }
            bridges
        },
        cx,
    );
}

pub fn refetch_after_dispatch(name: &str, cx: &mut App) {
    let reconnected = matches!(name, "READY" | "RESUME");
    if !reconnected && !matches!(name, "SPACE_CREATE" | "SPACE_DELETE") {
        return;
    }
    query_client::refetch(&bridges_key(), cx);
    if reconnected {
        let detail_ids: Vec<String> =
            query_client::data_with_prefix::<BridgeDetail>(&["me", "bridges"], cx)
                .into_iter()
                .map(|detail| detail.bridge.id.clone())
                .collect();
        for bridge_id in detail_ids {
            query_client::refetch(&bridge_key(&bridge_id), cx);
        }
    }
}

pub fn bridges(cx: &App) -> &[BridgeSummary] {
    query_client::data::<Vec<BridgeSummary>>(&bridges_key(), cx)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub fn bridge_key(bridge_id: &str) -> QueryKey {
    QueryKey::new(["me", "bridges", bridge_id])
}

pub fn bridge_messages_key(bridge_id: &str) -> QueryKey {
    QueryKey::new(["me", "bridges", bridge_id, "messages"])
}

pub fn inventory_key(bridge_id: &str, minecraft_uuid: &str) -> QueryKey {
    QueryKey::new([
        "bridges".to_owned(),
        bridge_id.to_owned(),
        "inventories".to_owned(),
        minecraft_uuid.to_lowercase(),
    ])
}

fn apply_inventory_update(data: &serde_json::Value, cx: &mut App) {
    let Some(bridge_id) = data.get("bridgeId").and_then(serde_json::Value::as_str) else {
        return;
    };
    let Ok(update) = serde_json::from_value::<BridgeInventory>(data.clone()) else {
        return;
    };
    let key = inventory_key(bridge_id, &update.minecraft_uuid);
    if query_client::data::<Vec<BridgeInventory>>(&key, cx).is_some() {
        query_client::update_data::<Vec<BridgeInventory>>(
            &key,
            |inventories| merge_inventory(inventories, update),
            cx,
        );
    } else {
        query_client::set_data(&key, vec![update], QueryOptions::once(), cx);
    }
}

pub fn inventory_edits_key(bridge_id: &str, minecraft_uuid: &str) -> QueryKey {
    QueryKey::new([
        "bridges".to_owned(),
        bridge_id.to_owned(),
        "inventoryEdits".to_owned(),
        minecraft_uuid.to_lowercase(),
    ])
}

pub fn inventory_edits(bridge_id: &str, minecraft_uuid: &str, cx: &App) -> InventoryEditsState {
    query_client::data::<InventoryEditsState>(&inventory_edits_key(bridge_id, minecraft_uuid), cx)
        .cloned()
        .unwrap_or_default()
}

pub fn update_inventory_edits(
    bridge_id: &str,
    minecraft_uuid: &str,
    update: impl FnOnce(&InventoryEditsState) -> InventoryEditsState,
    cx: &mut App,
) {
    let key = inventory_edits_key(bridge_id, minecraft_uuid);
    let next = update(&inventory_edits(bridge_id, minecraft_uuid, cx));
    query_client::set_data(&key, next, QueryOptions::once(), cx);
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InventoryEditsPayload {
    bridge_id: String,
    minecraft_uuid: String,
    #[serde(default)]
    edits: Vec<InventoryEdit>,
    #[serde(default)]
    editable_servers: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InventoryEditUpdatePayload {
    bridge_id: String,
    minecraft_uuid: String,
    #[serde(default)]
    edits: Vec<InventoryEdit>,
    #[serde(default)]
    inventory: Option<serde_json::Value>,
}

pub fn edit_inventory(
    bridge_id: String,
    minecraft_uuid: String,
    server_id: String,
    op: InventoryEditOp,
    cx: &mut App,
) -> Task<Result<InventoryEditAck, String>> {
    let request = crate::stores::gateway_requests::request(
        Opcode::InventoryEdit,
        serde_json::json!({
            "bridgeId": bridge_id,
            "minecraftUuid": minecraft_uuid,
            "serverId": server_id,
            "op": op,
        }),
        cx,
    );
    cx.spawn(async move |cx| {
        let ack: InventoryEditAck =
            serde_json::from_value(request.await?).map_err(|error| error.to_string())?;
        if ack.ok
            && let Some(edit) = ack.edit.clone()
        {
            cx.update(|cx| {
                update_inventory_edits(
                    &bridge_id,
                    &minecraft_uuid,
                    |state| apply_edit_updates(state, &[edit]),
                    cx,
                )
            });
        }
        Ok(ack)
    })
}

pub fn cancel_inventory_edit(
    bridge_id: &str,
    edit_id: &str,
    cx: &mut App,
) -> Task<Result<InventoryEditAck, String>> {
    let request = crate::stores::gateway_requests::request(
        Opcode::InventoryEditCancel,
        serde_json::json!({ "bridgeId": bridge_id, "editId": edit_id }),
        cx,
    );
    cx.spawn(async move |_cx| {
        serde_json::from_value(request.await?).map_err(|error| error.to_string())
    })
}

pub fn apply_dispatch(name: &str, data: &serde_json::Value, cx: &mut App) {
    if name == "BRIDGE_INVENTORY_UPDATE" {
        apply_inventory_update(data, cx);
        return;
    }
    if name == "BRIDGE_INVENTORY_EDITS" {
        if let Ok(payload) = serde_json::from_value::<InventoryEditsPayload>(data.clone()) {
            update_inventory_edits(
                &payload.bridge_id,
                &payload.minecraft_uuid,
                |state| InventoryEditsState {
                    edits: payload.edits.clone(),
                    editable_servers: payload.editable_servers.clone(),
                    recent_results: state.recent_results.clone(),
                },
                cx,
            );
        }
        return;
    }
    if name == "BRIDGE_INVENTORY_EDIT_UPDATE" {
        if let Ok(payload) = serde_json::from_value::<InventoryEditUpdatePayload>(data.clone()) {
            if let Some(inventory) = payload.inventory.as_ref() {
                apply_inventory_update(inventory, cx);
            }
            if !payload.edits.is_empty() {
                update_inventory_edits(
                    &payload.bridge_id,
                    &payload.minecraft_uuid,
                    |state| apply_edit_updates(state, &payload.edits),
                    cx,
                );
            }
        }
        return;
    }
    for patch in bridge_cache_patches(name, data) {
        apply_patch(&patch, cx);
    }
}

fn apply_patch(patch: &BridgeCachePatch, cx: &mut App) {
    let bridge_id = patch.bridge_id().to_owned();
    query_client::update_data::<Vec<BridgeSummary>>(
        &bridges_key(),
        |bridges| patch.apply_to_list(bridges),
        cx,
    );
    query_client::update_data::<BridgeDetail>(
        &bridge_key(&bridge_id),
        |detail| patch.apply_to_detail(detail),
        cx,
    );
    match patch {
        BridgeCachePatch::MemberAdded { name, .. } => {
            query_client::invalidate(&["me", "bridges"], cx);
            if let Some(name) = name {
                crate::components::toast::show_info(
                    t_args("settings:minecraftBridge.joinedToast", &[("name", name)]),
                    cx,
                );
            }
        }
        BridgeCachePatch::MemberRemoved { .. } => {
            query_client::remove(&["me", "bridges", &bridge_id], cx);
            query_client::invalidate(&["me", "bridges"], cx);
        }
        BridgeCachePatch::PlayerLeft { .. } => {
            query_client::invalidate(&["bridges", &bridge_id, "inventories", "known"], cx);
        }
        _ => {}
    }
}
