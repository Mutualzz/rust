use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, Context, Entity, SharedString, Task, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::bridges::{
    BridgeInventory, InventoryEdit, InventoryEditOp, InventoryEditStatus, InventoryEditsState,
    InventorySlot, SlotContainer, SlotRef, clamp_stack_amount, is_valid_item_id, item_name,
    normalize_item_id, project_inventory,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::minecraft::inventory::{ServerInventoryEditing, SlotEditing, SlotFlash};
use crate::stores::bridge_queries::{cancel_inventory_edit, edit_inventory};

use super::bridge_inventory_modal::BridgeInventoryModal;

const FLASH_DURATION: Duration = Duration::from_millis(1200);
const AMOUNT_INPUT_WIDTH: f32 = 90.0;
const PENDING_LIST_MAX_HEIGHT: f32 = 160.0;
const PENDING_ICON_SIZE: f32 = 14.0;

#[derive(Default)]
pub struct InventoryEditingState {
    selected: HashMap<String, String>,
    flash: HashMap<String, SlotFlash>,
    flash_generation: u64,
    seen_results: HashMap<String, String>,
    my_edits: HashSet<String>,
    editor_source: Option<String>,
    confirm_remove: bool,
    pending_open: HashSet<String>,
    confirm_all: HashSet<String>,
    flash_tasks: HashMap<String, Task<()>>,
}

pub struct EditingInputs {
    pub amount: Entity<InputState>,
    pub item_type: Entity<InputState>,
}

fn small(props: ButtonProps) -> ButtonProps {
    ButtonProps {
        size: SizeValue::Size(Size::Sm),
        ..props
    }
}

fn slot_label(slot: SlotRef) -> String {
    t_args(
        if slot.container == SlotContainer::EnderChest {
            "settings:minecraftBridge.inventoryEditSlotEnder"
        } else {
            "settings:minecraftBridge.inventoryEditSlot"
        },
        &[("slot", &slot.slot)],
    )
}

fn describe_edit(op: &InventoryEditOp) -> String {
    match op {
        InventoryEditOp::Move { from, to } => {
            format!("{} → {}", slot_label(*from), slot_label(*to))
        }
        InventoryEditOp::Remove { container, slot } => t_args(
            "settings:minecraftBridge.inventoryEditRemove",
            &[(
                "slot",
                &slot_label(SlotRef {
                    container: *container,
                    slot: *slot,
                }),
            )],
        ),
        InventoryEditOp::Amount {
            container,
            slot,
            amount,
        } => t_args(
            "settings:minecraftBridge.inventoryEditAmount",
            &[
                (
                    "slot",
                    &slot_label(SlotRef {
                        container: *container,
                        slot: *slot,
                    }),
                ),
                ("amount", amount),
            ],
        ),
        InventoryEditOp::Give {
            container,
            slot,
            item_type,
            amount,
        } => t_args(
            "settings:minecraftBridge.inventoryEditGive",
            &[
                (
                    "slot",
                    &slot_label(SlotRef {
                        container: *container,
                        slot: *slot,
                    }),
                ),
                ("amount", amount),
                ("item", &item_name(item_type)),
            ],
        ),
    }
}

impl BridgeInventoryModal {
    fn run_edit(&mut self, server_id: String, op: InventoryEditOp, cx: &mut Context<Self>) {
        let Some(minecraft_uuid) = self.player_uuid() else {
            return;
        };
        let task = edit_inventory(self.bridge_id.clone(), minecraft_uuid, server_id, op, cx);
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| match result {
                Err(message) => crate::components::toast::show_error(message, cx),
                Ok(ack) if !ack.ok => {
                    crate::components::toast::show_error(ack.message.unwrap_or_default(), cx)
                }
                Ok(ack) => {
                    if let Some(edit) = ack.edit {
                        modal.editing.my_edits.insert(edit.id);
                    }
                }
            });
        })
        .detach();
    }

    fn cancel_edit(&mut self, edit_id: String, cx: &mut Context<Self>) {
        let task = cancel_inventory_edit(&self.bridge_id, &edit_id, cx);
        cx.spawn(async move |_modal, cx| {
            let result = task.await;
            cx.update(|cx| match result {
                Err(message) => crate::components::toast::show_error(message, cx),
                Ok(ack) if !ack.ok => {
                    crate::components::toast::show_error(ack.message.unwrap_or_default(), cx)
                }
                Ok(ack) => crate::components::toast::show_success(
                    t_count(
                        "settings:minecraftBridge.inventoryEditsCancelled",
                        ack.cancelled.unwrap_or(1) as i64,
                        &[],
                    ),
                    cx,
                ),
            });
        })
        .detach();
    }

    fn process_results(
        &mut self,
        server_id: &str,
        results: &[InventoryEdit],
        cx: &mut Context<Self>,
    ) {
        let key = results
            .iter()
            .map(|result| format!("{}:{:?}", result.id, result.status))
            .collect::<Vec<_>>()
            .join(",");
        let Some(seen) = self.editing.seen_results.get(server_id) else {
            self.editing.seen_results.insert(server_id.to_owned(), key);
            return;
        };
        if key.is_empty() || *seen == key {
            return;
        }
        self.editing.seen_results.insert(server_id.to_owned(), key);
        let finished: Vec<&InventoryEdit> = results
            .iter()
            .filter(|result| result.status != InventoryEditStatus::Cancelled)
            .collect();
        if finished.is_empty() {
            return;
        }
        let mut flash: HashMap<String, bool> = HashMap::new();
        for result in &finished {
            for slot_key in result.op.slot_keys() {
                let previous = flash.get(&slot_key).copied().unwrap_or(true);
                flash.insert(
                    slot_key,
                    previous && result.status == InventoryEditStatus::Applied,
                );
            }
        }
        let mut rejected: Vec<&&InventoryEdit> = finished
            .iter()
            .filter(|result| {
                result.status == InventoryEditStatus::Rejected
                    && self.editing.my_edits.contains(&result.id)
            })
            .collect();
        rejected.sort_by_key(|result| result.id.parse::<u128>().unwrap_or_default());
        if let Some(first) = rejected.first() {
            let message = first.message.clone().unwrap_or_default();
            let count = rejected.len() - 1;
            crate::components::toast::show_error(
                t_args(
                    if rejected.len() > 1 {
                        "settings:minecraftBridge.inventoryEditRejectedMore"
                    } else {
                        "settings:minecraftBridge.inventoryEditRejected"
                    },
                    &[("message", &message), ("count", &count)],
                ),
                cx,
            );
        }
        for result in results {
            self.editing.my_edits.remove(&result.id);
        }
        self.editing.flash_generation += 1;
        let generation = self.editing.flash_generation;
        self.editing.flash.insert(
            server_id.to_owned(),
            SlotFlash {
                results: flash,
                generation,
            },
        );
        let clear_server = server_id.to_owned();
        self.editing.flash_tasks.insert(
            server_id.to_owned(),
            cx.spawn(async move |modal, cx| {
                cx.background_executor().timer(FLASH_DURATION).await;
                let _ = modal.update(cx, |modal, cx| {
                    if modal
                        .editing
                        .flash
                        .get(&clear_server)
                        .is_some_and(|flash| flash.generation == generation)
                    {
                        modal.editing.flash.remove(&clear_server);
                        cx.notify();
                    }
                });
            }),
        );
    }

    fn sync_editor(
        &mut self,
        source: String,
        item: Option<&InventorySlot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.editor_source.as_ref() == Some(&source) {
            return;
        }
        self.editing.editor_source = Some(source);
        self.editing.confirm_remove = false;
        let amount = item.map_or(1, |item| item.amount).to_string();
        self.editing_inputs
            .amount
            .update(cx, |input, cx| input.set_content(amount, window, cx));
        self.editing_inputs
            .item_type
            .update(cx, |input, cx| input.set_content("", window, cx));
    }

    fn slot_editor(
        &self,
        server_id: &str,
        slot: SlotRef,
        item: Option<&InventorySlot>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let amount = clamp_stack_amount(self.editing_inputs.amount.read(cx).text());
        let amount_input = div().w(px(AMOUNT_INPUT_WIDTH)).child(Input::new(
            "inventory-edit-amount",
            &self.editing_inputs.amount,
            InputProps {
                size: SizeValue::Size(Size::Sm),
                full_width: true,
                ..InputProps::default()
            },
        ));
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0));
        let server = server_id.to_owned();
        let Some(item) = item else {
            let item_id = normalize_item_id(self.editing_inputs.item_type.read(cx).text());
            let valid = is_valid_item_id(&item_id);
            return row
                .child(Input::new(
                    "inventory-edit-type",
                    &self.editing_inputs.item_type,
                    InputProps {
                        size: SizeValue::Size(Size::Sm),
                        ..InputProps::default()
                    },
                ))
                .child(amount_input)
                .child(
                    Button::new(
                        "inventory-edit-give",
                        t("settings:minecraftBridge.inventoryGive"),
                        small(ButtonProps {
                            disabled: !valid,
                            ..button::default_props()
                        }),
                    )
                    .on_click(cx.listener(
                        move |modal, _event, _window, cx| {
                            modal.run_edit(
                                server.clone(),
                                InventoryEditOp::Give {
                                    container: slot.container,
                                    slot: slot.slot,
                                    item_type: format!("minecraft:{item_id}"),
                                    amount,
                                },
                                cx,
                            )
                        },
                    )),
                )
                .into_any_element();
        };
        let current_amount = item.amount;
        let remove_server = server.clone();
        let confirming = self.editing.confirm_remove;
        row.child(
            div()
                .typography(TypographyLevel::BodySm)
                .child(item_name(&item.item_type)),
        )
        .child(amount_input)
        .child(
            Button::new(
                "inventory-edit-amount-save",
                t("settings:minecraftBridge.inventorySetAmount"),
                small(ButtonProps {
                    variant: Variant::Soft,
                    disabled: amount == current_amount,
                    ..button::default_props()
                }),
            )
            .on_click(cx.listener(move |modal, _event, _window, cx| {
                modal.run_edit(
                    server.clone(),
                    InventoryEditOp::Amount {
                        container: slot.container,
                        slot: slot.slot,
                        amount,
                    },
                    cx,
                )
            })),
        )
        .child(
            Button::new(
                "inventory-edit-remove",
                if confirming {
                    t("settings:minecraftBridge.inventoryRemoveConfirm")
                } else {
                    t("settings:minecraftBridge.inventoryRemove")
                },
                small(ButtonProps {
                    color: Color::Danger.into(),
                    variant: if confirming {
                        Variant::Solid
                    } else {
                        Variant::Soft
                    },
                    ..button::default_props()
                }),
            )
            .on_click(cx.listener(move |modal, _event, _window, cx| {
                if modal.editing.confirm_remove {
                    modal.run_edit(
                        remove_server.clone(),
                        InventoryEditOp::Remove {
                            container: slot.container,
                            slot: slot.slot,
                        },
                        cx,
                    );
                } else {
                    modal.editing.confirm_remove = true;
                    cx.notify();
                }
            })),
        )
        .into_any_element()
    }

    fn pending_edit_list(
        &self,
        edits: &[InventoryEdit],
        queue: &[InventoryEdit],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .children(edits.iter().map(|edit| {
                let position = queue
                    .iter()
                    .position(|entry| entry.id == edit.id)
                    .unwrap_or_default();
                let later = queue.len().saturating_sub(position + 1);
                let edit_id = edit.id.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(describe_edit(&edit.op)),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("inventory-cancel-{}", edit.id)),
                            if later > 0 {
                                t_count(
                                    "settings:minecraftBridge.inventoryCancelEditWithLater",
                                    later as i64,
                                    &[],
                                )
                            } else {
                                t("settings:minecraftBridge.inventoryCancelEdit")
                            },
                            small(ButtonProps {
                                variant: Variant::Plain,
                                ..button::default_props()
                            }),
                        )
                        .on_click(cx.listener(
                            move |modal, _event, _window, cx| {
                                modal.cancel_edit(edit_id.clone(), cx)
                            },
                        )),
                    )
            }))
            .into_any_element()
    }

    fn pending_edits_bar(
        &self,
        server_id: &str,
        edits: &[InventoryEdit],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let first = edits.first()?.id.clone();
        let open = self.editing.pending_open.contains(server_id);
        let confirming = self.editing.confirm_all.contains(server_id);
        let toggle_server = server_id.to_owned();
        let cancel_server = server_id.to_owned();
        let list = open.then(|| {
            div()
                .id(SharedString::from(format!("inventory-pending-{server_id}")))
                .max_h(px(PENDING_LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .child(self.pending_edit_list(edits, edits, cx))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(Icon::new(IconName::Clock).size(px(PENDING_ICON_SIZE)))
                        .child(div().typography(TypographyLevel::BodyXs).child(t_count(
                            "settings:minecraftBridge.inventoryPendingEdits",
                            edits.len() as i64,
                            &[],
                        )))
                        .child(
                            Button::new(
                                SharedString::from(format!("inventory-pending-toggle-{server_id}")),
                                if open {
                                    t("settings:minecraftBridge.inventoryPendingHide")
                                } else {
                                    t("settings:minecraftBridge.inventoryPendingShow")
                                },
                                small(ButtonProps {
                                    variant: Variant::Plain,
                                    ..button::default_props()
                                }),
                            )
                            .on_click(cx.listener(
                                move |modal, _event, _window, cx| {
                                    if !modal.editing.pending_open.remove(&toggle_server) {
                                        modal.editing.pending_open.insert(toggle_server.clone());
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            Button::new(
                                SharedString::from(format!("inventory-cancel-all-{server_id}")),
                                if confirming {
                                    t("settings:minecraftBridge.inventoryCancelAllConfirm")
                                } else {
                                    t("settings:minecraftBridge.inventoryCancelAll")
                                },
                                small(ButtonProps {
                                    color: Color::Danger.into(),
                                    variant: if confirming {
                                        Variant::Solid
                                    } else {
                                        Variant::Plain
                                    },
                                    ..button::default_props()
                                }),
                            )
                            .on_click(cx.listener(
                                move |modal, _event, _window, cx| {
                                    if modal.editing.confirm_all.remove(&cancel_server) {
                                        modal.cancel_edit(first.clone(), cx);
                                    } else {
                                        modal.editing.confirm_all.insert(cancel_server.clone());
                                    }
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .children(list)
                .into_any_element(),
        )
    }

    pub(super) fn server_editing(
        &mut self,
        snapshot: &BridgeInventory,
        state: &InventoryEditsState,
        live: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (
        Vec<InventorySlot>,
        Vec<InventorySlot>,
        Option<ServerInventoryEditing>,
    ) {
        if !state.editable_servers.contains(&snapshot.server_id) {
            return (
                snapshot.inventory.clone(),
                snapshot.ender_chest.clone(),
                None,
            );
        }
        let server_id = snapshot.server_id.clone();
        let server_edits: Vec<InventoryEdit> = state
            .edits
            .iter()
            .filter(|edit| edit.server_id == server_id)
            .cloned()
            .collect();
        let results: Vec<InventoryEdit> = state
            .recent_results
            .iter()
            .filter(|edit| edit.server_id == server_id)
            .cloned()
            .collect();
        self.process_results(&server_id, &results, cx);
        let projection = project_inventory(snapshot, &server_edits);
        let selected = self.editing.selected.get(&server_id).cloned();
        let slot_panel = selected.as_deref().and_then(SlotRef::parse).map(|slot| {
            let item = match slot.container {
                SlotContainer::Inventory => projection.inventory.iter(),
                SlotContainer::EnderChest => projection.ender_chest.iter(),
            }
            .find(|item| item.slot == slot.slot)
            .cloned();
            let source = format!(
                "{server_id}:{}:{}:{}",
                slot.key(),
                item.as_ref()
                    .map(|item| item.item_type.as_str())
                    .unwrap_or_default(),
                item.as_ref().map_or(0, |item| item.amount)
            );
            self.sync_editor(source, item.as_ref(), window, cx);
            let slot_edits: Vec<InventoryEdit> = server_edits
                .iter()
                .filter(|edit| edit.op.slot_keys().contains(&slot.key()))
                .cloned()
                .collect();
            let editor = self.slot_editor(&server_id, slot, item.as_ref(), cx);
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(editor)
                .when(!slot_edits.is_empty(), |column| {
                    column
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .child(t("settings:minecraftBridge.inventorySlotPending")),
                        )
                        .child(self.pending_edit_list(&slot_edits, &server_edits, cx))
                })
                .into_any_element()
        });
        let pending_bar = self.pending_edits_bar(&server_id, &server_edits, cx);
        let select_modal = cx.weak_entity();
        let select_server = server_id.clone();
        let move_modal = cx.weak_entity();
        let move_server = server_id.clone();
        let editing = ServerInventoryEditing {
            slots: SlotEditing {
                server_id: server_id.clone(),
                pending: projection.pending.clone(),
                selected,
                live,
                flash: self.editing.flash.get(&server_id).cloned(),
                on_select: Rc::new(move |key, _window, cx| {
                    let _ = select_modal.update(cx, |modal, cx| {
                        if modal.editing.selected.get(&select_server) == Some(&key) {
                            modal.editing.selected.remove(&select_server);
                        } else {
                            modal.editing.selected.insert(select_server.clone(), key);
                        }
                        cx.notify();
                    });
                }),
                on_move: Rc::new(move |from, to, _window, cx| {
                    let (Some(from), Some(to)) = (SlotRef::parse(&from), SlotRef::parse(&to))
                    else {
                        return;
                    };
                    let _ = move_modal.update(cx, |modal, cx| {
                        modal.run_edit(move_server.clone(), InventoryEditOp::Move { from, to }, cx)
                    });
                }),
            },
            pending_bar,
            slot_panel,
        };
        (projection.inventory, projection.ender_chest, Some(editing))
    }
}
