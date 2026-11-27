use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{BridgeInventory, InventorySlot};

pub const MAX_STACK_AMOUNT: u32 = 99;
const MAX_ITEM_ID_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlotContainer {
    Inventory,
    EnderChest,
}

impl SlotContainer {
    pub fn key(self) -> &'static str {
        match self {
            SlotContainer::Inventory => "inventory",
            SlotContainer::EnderChest => "enderChest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotRef {
    pub container: SlotContainer,
    pub slot: u32,
}

impl SlotRef {
    pub fn key(self) -> String {
        format!("{}:{}", self.container.key(), self.slot)
    }

    pub fn parse(key: &str) -> Option<Self> {
        let (container, slot) = key.split_once(':')?;
        let container = match container {
            "inventory" => SlotContainer::Inventory,
            "enderChest" => SlotContainer::EnderChest,
            _ => return None,
        };
        Some(Self {
            container,
            slot: slot.parse().ok()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum InventoryEditOp {
    Remove {
        container: SlotContainer,
        slot: u32,
    },
    Amount {
        container: SlotContainer,
        slot: u32,
        amount: u32,
    },
    Give {
        container: SlotContainer,
        slot: u32,
        #[serde(rename = "type")]
        item_type: String,
        amount: u32,
    },
    Move {
        from: SlotRef,
        to: SlotRef,
    },
}

impl InventoryEditOp {
    pub fn slot_keys(&self) -> Vec<String> {
        match self {
            InventoryEditOp::Move { from, to } => vec![from.key(), to.key()],
            InventoryEditOp::Remove { container, slot }
            | InventoryEditOp::Amount {
                container, slot, ..
            }
            | InventoryEditOp::Give {
                container, slot, ..
            } => vec![
                SlotRef {
                    container: *container,
                    slot: *slot,
                }
                .key(),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InventoryEditStatus {
    Pending,
    Applied,
    Rejected,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryEdit {
    pub id: String,
    pub server_id: String,
    pub minecraft_uuid: String,
    pub op: InventoryEditOp,
    pub status: InventoryEditStatus,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryEditAck {
    pub ok: bool,
    #[serde(default)]
    pub edit: Option<InventoryEdit>,
    #[serde(default)]
    pub cancelled: Option<usize>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryEditsState {
    pub edits: Vec<InventoryEdit>,
    pub editable_servers: Vec<String>,
    pub recent_results: Vec<InventoryEdit>,
}

fn edit_order(edit: &InventoryEdit) -> u128 {
    edit.id.parse().unwrap_or_default()
}

pub fn apply_edit_updates(
    state: &InventoryEditsState,
    updates: &[InventoryEdit],
) -> InventoryEditsState {
    let finished: Vec<InventoryEdit> = updates
        .iter()
        .filter(|edit| edit.status != InventoryEditStatus::Pending)
        .cloned()
        .collect();
    let finished_ids: HashSet<&str> = finished
        .iter()
        .chain(state.recent_results.iter())
        .map(|edit| edit.id.as_str())
        .collect();
    let changed: HashSet<&str> = updates.iter().map(|edit| edit.id.as_str()).collect();
    let mut edits: Vec<InventoryEdit> = state
        .edits
        .iter()
        .filter(|edit| !changed.contains(edit.id.as_str()))
        .cloned()
        .chain(
            updates
                .iter()
                .filter(|edit| {
                    edit.status == InventoryEditStatus::Pending
                        && !finished_ids.contains(edit.id.as_str())
                })
                .cloned(),
        )
        .collect();
    edits.sort_by_key(edit_order);
    InventoryEditsState {
        edits,
        editable_servers: state.editable_servers.clone(),
        recent_results: if finished.is_empty() {
            state.recent_results.clone()
        } else {
            finished
        },
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryProjection {
    pub inventory: Vec<InventorySlot>,
    pub ender_chest: Vec<InventorySlot>,
    pub pending: HashSet<String>,
}

pub fn project_inventory(
    snapshot: &BridgeInventory,
    edits: &[InventoryEdit],
) -> InventoryProjection {
    let mut slots: BTreeMap<SlotRef, Option<InventorySlot>> = BTreeMap::new();
    for item in &snapshot.inventory {
        slots.insert(
            SlotRef {
                container: SlotContainer::Inventory,
                slot: item.slot,
            },
            Some(item.clone()),
        );
    }
    for item in &snapshot.ender_chest {
        slots.insert(
            SlotRef {
                container: SlotContainer::EnderChest,
                slot: item.slot,
            },
            Some(item.clone()),
        );
    }
    let mut pending = HashSet::new();
    for edit in edits.iter().filter(|edit| {
        edit.server_id == snapshot.server_id && edit.status == InventoryEditStatus::Pending
    }) {
        match &edit.op {
            InventoryEditOp::Move { from, to } => {
                let moving = slots.get(from).cloned().flatten();
                let target = slots.get(to).cloned().flatten();
                slots.insert(*from, target);
                slots.insert(*to, moving);
                pending.insert(from.key());
                pending.insert(to.key());
            }
            InventoryEditOp::Remove { container, slot } => {
                let key = SlotRef {
                    container: *container,
                    slot: *slot,
                };
                slots.insert(key, None);
                pending.insert(key.key());
            }
            InventoryEditOp::Amount {
                container,
                slot,
                amount,
            } => {
                let key = SlotRef {
                    container: *container,
                    slot: *slot,
                };
                if let Some(Some(current)) = slots.get_mut(&key) {
                    current.amount = *amount;
                }
                pending.insert(key.key());
            }
            InventoryEditOp::Give {
                container,
                slot,
                item_type,
                amount,
            } => {
                let key = SlotRef {
                    container: *container,
                    slot: *slot,
                };
                slots.insert(
                    key,
                    Some(InventorySlot {
                        slot: *slot,
                        item_type: item_type.clone(),
                        amount: *amount,
                        enchanted: None,
                        color: None,
                        trim: None,
                    }),
                );
                pending.insert(key.key());
            }
        }
    }
    let collect = |container: SlotContainer| -> Vec<InventorySlot> {
        slots
            .iter()
            .filter(|(key, _item)| key.container == container)
            .filter_map(|(key, item)| {
                item.as_ref().map(|item| InventorySlot {
                    slot: key.slot,
                    ..item.clone()
                })
            })
            .collect()
    };
    InventoryProjection {
        inventory: collect(SlotContainer::Inventory),
        ender_chest: collect(SlotContainer::EnderChest),
        pending,
    }
}

impl PartialOrd for SlotRef {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SlotRef {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.container.key(), self.slot).cmp(&(other.container.key(), other.slot))
    }
}

pub fn normalize_item_id(input: &str) -> String {
    let lowered = input.trim().to_lowercase();
    let without_namespace = lowered.strip_prefix("minecraft:").unwrap_or(&lowered);
    let mut normalized = String::with_capacity(without_namespace.len());
    let mut in_whitespace = false;
    for character in without_namespace.chars() {
        if character.is_whitespace() {
            if !in_whitespace {
                normalized.push('_');
            }
            in_whitespace = true;
        } else {
            normalized.push(character);
            in_whitespace = false;
        }
    }
    normalized
}

pub fn is_valid_item_id(item_id: &str) -> bool {
    (1..=MAX_ITEM_ID_LENGTH).contains(&item_id.len())
        && item_id.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

pub fn clamp_stack_amount(input: &str) -> u32 {
    let digits: String = input
        .trim()
        .chars()
        .enumerate()
        .take_while(|(index, character)| {
            character.is_ascii_digit() || (*index == 0 && (*character == '-' || *character == '+'))
        })
        .map(|(_index, character)| character)
        .collect();
    let parsed = digits
        .parse::<i64>()
        .ok()
        .filter(|value| *value != 0)
        .unwrap_or(1);
    parsed.clamp(1, MAX_STACK_AMOUNT as i64) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn edit(id: &str, status: InventoryEditStatus, op: InventoryEditOp) -> InventoryEdit {
        InventoryEdit {
            id: id.to_owned(),
            server_id: "survival".to_owned(),
            minecraft_uuid: "uuid".to_owned(),
            op,
            status,
            message: None,
        }
    }

    fn slot(slot: u32, item_type: &str, amount: u32) -> InventorySlot {
        InventorySlot {
            slot,
            item_type: item_type.to_owned(),
            amount,
            enchanted: None,
            color: None,
            trim: None,
        }
    }

    fn inventory_ref(slot: u32) -> SlotRef {
        SlotRef {
            container: SlotContainer::Inventory,
            slot,
        }
    }

    #[test]
    fn ops_serialize_like_the_validator() {
        let op = InventoryEditOp::Give {
            container: SlotContainer::EnderChest,
            slot: 3,
            item_type: "minecraft:stone".to_owned(),
            amount: 5,
        };
        assert_eq!(
            serde_json::to_value(&op).unwrap(),
            json!({ "kind": "give", "container": "enderChest", "slot": 3, "type": "minecraft:stone", "amount": 5 })
        );
        let moved: InventoryEditOp = serde_json::from_value(json!({
            "kind": "move",
            "from": { "container": "inventory", "slot": 1 },
            "to": { "container": "inventory", "slot": 2 }
        }))
        .unwrap();
        assert_eq!(moved.slot_keys(), vec!["inventory:1", "inventory:2"]);
        assert_eq!(
            SlotRef::parse("enderChest:7"),
            Some(SlotRef {
                container: SlotContainer::EnderChest,
                slot: 7
            })
        );
    }

    #[test]
    fn updates_drop_finished_edits_and_keep_order() {
        let move_op = InventoryEditOp::Move {
            from: inventory_ref(1),
            to: inventory_ref(2),
        };
        let state = InventoryEditsState {
            edits: vec![edit("20", InventoryEditStatus::Pending, move_op.clone())],
            ..InventoryEditsState::default()
        };
        let next = apply_edit_updates(
            &state,
            &[
                edit("10", InventoryEditStatus::Pending, move_op.clone()),
                edit("20", InventoryEditStatus::Applied, move_op.clone()),
            ],
        );
        assert_eq!(next.edits.len(), 1);
        assert_eq!(next.edits[0].id, "10");
        assert_eq!(next.recent_results[0].id, "20");
    }

    #[test]
    fn projection_applies_pending_edits_in_order() {
        let snapshot = BridgeInventory {
            server_id: "survival".to_owned(),
            minecraft_uuid: "uuid".to_owned(),
            minecraft_name: "Steve".to_owned(),
            inventory: vec![slot(1, "minecraft:stone", 10), slot(2, "minecraft:dirt", 3)],
            ender_chest: Vec::new(),
            captured_at: "now".to_owned(),
        };
        let edits = vec![
            edit(
                "1",
                InventoryEditStatus::Pending,
                InventoryEditOp::Move {
                    from: inventory_ref(1),
                    to: inventory_ref(2),
                },
            ),
            edit(
                "2",
                InventoryEditStatus::Pending,
                InventoryEditOp::Amount {
                    container: SlotContainer::Inventory,
                    slot: 2,
                    amount: 64,
                },
            ),
            edit(
                "3",
                InventoryEditStatus::Pending,
                InventoryEditOp::Give {
                    container: SlotContainer::EnderChest,
                    slot: 0,
                    item_type: "minecraft:apple".to_owned(),
                    amount: 1,
                },
            ),
            edit(
                "4",
                InventoryEditStatus::Applied,
                InventoryEditOp::Remove {
                    container: SlotContainer::Inventory,
                    slot: 1,
                },
            ),
        ];
        let projection = project_inventory(&snapshot, &edits);
        assert_eq!(
            projection.inventory,
            vec![slot(1, "minecraft:dirt", 3), slot(2, "minecraft:stone", 64)]
        );
        assert_eq!(projection.ender_chest, vec![slot(0, "minecraft:apple", 1)]);
        assert!(projection.pending.contains("inventory:1"));
        assert!(projection.pending.contains("enderChest:0"));
    }

    #[test]
    fn item_ids_and_amounts_are_cleaned_like_electron() {
        assert_eq!(
            normalize_item_id("  Minecraft:Diamond  Sword "),
            "diamond_sword"
        );
        assert!(is_valid_item_id("diamond_sword"));
        assert!(!is_valid_item_id("diamond-sword"));
        assert_eq!(clamp_stack_amount("150"), 99);
        assert_eq!(clamp_stack_amount("abc"), 1);
        assert_eq!(clamp_stack_amount("12x"), 12);
        assert_eq!(clamp_stack_amount("0"), 1);
    }
}
