use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, Subscription, Window, div, prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{BridgeDetail, BridgeInventory, MinecraftLink, bridge_server_label};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, GatewayCommand, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Modal, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::minecraft::inventory::server_inventory;
use crate::components::modals::modal_form::modal_card;
use crate::components::space_settings::minecraft_bridge::link_account::{
    LinkAccountEvent, LinkAccountModal,
};
use crate::stores::bridge_queries::{bridge_key, inventory_key};
use crate::stores::{gateway_requests, query_client};

pub enum BridgeInventoryEvent {
    Close,
}

#[derive(Clone)]
pub enum BridgeInventoryTarget {
    Mine,
    Player {
        space_id: String,
        minecraft_uuid: String,
        minecraft_name: String,
    },
}

pub struct BridgeInventoryModal {
    rest: RestClient,
    pub(super) bridge_id: String,
    target: BridgeInventoryTarget,
    client_state: Entity<ClientState>,
    subscribed_uuid: Option<String>,
    link_account: Option<(Entity<LinkAccountModal>, Subscription)>,
    confirming: bool,
    deleting: bool,
    pub(super) editing: super::bridge_inventory_editing::InventoryEditingState,
    pub(super) editing_inputs: super::bridge_inventory_editing::EditingInputs,
    _input_subscriptions: Vec<Subscription>,
    _release: Subscription,
}

impl EventEmitter<BridgeInventoryEvent> for BridgeInventoryModal {}

fn link_key() -> QueryKey {
    QueryKey::new(["me", "bridges", "link"])
}

impl BridgeInventoryModal {
    pub fn new(
        rest: RestClient,
        bridge_id: String,
        target: BridgeInventoryTarget,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::components::views::bridge_chat_view::ensure_detail(&rest, &bridge_id, cx);
        let release = cx.on_release(|modal: &mut Self, cx| modal.unsubscribe(cx));
        let amount_input = cx.new(mutualzz_ui::InputState::new);
        let type_input = cx.new(|cx| {
            mutualzz_ui::InputState::new(cx)
                .with_placeholder(t("settings:minecraftBridge.inventoryGivePlaceholder"))
        });
        let input_subscriptions = vec![
            cx.subscribe(
                &amount_input,
                |_modal, _input, _event: &mutualzz_ui::InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &type_input,
                |_modal, _input, _event: &mutualzz_ui::InputStateEvent, cx| cx.notify(),
            ),
        ];
        Self {
            rest,
            bridge_id,
            target,
            client_state,
            subscribed_uuid: None,
            link_account: None,
            confirming: false,
            deleting: false,
            editing: Default::default(),
            editing_inputs: super::bridge_inventory_editing::EditingInputs {
                amount: amount_input,
                item_type: type_input,
            },
            _input_subscriptions: input_subscriptions,
            _release: release,
        }
    }

    pub(super) fn player_uuid(&self) -> Option<String> {
        match &self.target {
            BridgeInventoryTarget::Player { minecraft_uuid, .. } => Some(minecraft_uuid.clone()),
            BridgeInventoryTarget::Mine => None,
        }
    }

    fn unsubscribe(&mut self, cx: &gpui::App) {
        if let Some(minecraft_uuid) = self.subscribed_uuid.take() {
            gateway_requests::send(
                GatewayCommand::UnsubscribeInventory {
                    bridge_id: self.bridge_id.clone(),
                    minecraft_uuid,
                },
                cx,
            );
        }
    }

    fn sync_subscription(&mut self, minecraft_uuid: Option<&str>, cx: &gpui::App) {
        if self.subscribed_uuid.as_deref() == minecraft_uuid {
            return;
        }
        self.unsubscribe(cx);
        if let Some(minecraft_uuid) = minecraft_uuid {
            gateway_requests::send(
                GatewayCommand::SubscribeInventory {
                    bridge_id: self.bridge_id.clone(),
                    minecraft_uuid: minecraft_uuid.to_owned(),
                },
                cx,
            );
            self.subscribed_uuid = Some(minecraft_uuid.to_owned());
        }
    }

    fn ensure_link(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure(
            &link_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move { rest.minecraft_link().await }
            },
            cx,
        );
    }

    fn ensure_inventories(&self, minecraft_uuid: &str, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let bridge_id = self.bridge_id.clone();
        match &self.target {
            BridgeInventoryTarget::Mine => query_client::ensure(
                &inventory_key(&self.bridge_id, minecraft_uuid),
                QueryOptions::once(),
                move || {
                    let rest = rest.clone();
                    let bridge_id = bridge_id.clone();
                    async move { rest.my_bridge_inventories(&bridge_id).await }
                },
                cx,
            ),
            BridgeInventoryTarget::Player { space_id, .. } => {
                let space_id = space_id.clone();
                let uuid = minecraft_uuid.to_owned();
                query_client::ensure(
                    &inventory_key(&self.bridge_id, minecraft_uuid),
                    QueryOptions {
                        retry: 0,
                        ..QueryOptions::default()
                    },
                    move || {
                        let rest = rest.clone();
                        let space_id = space_id.clone();
                        let uuid = uuid.clone();
                        async move { rest.player_bridge_inventories(&space_id, &uuid).await }
                    },
                    cx,
                )
            }
        }
    }

    fn open_link_account(&mut self, space_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let bridge_id = self.bridge_id.clone();
        let modal = cx.new(|cx| LinkAccountModal::new(rest, space_id, bridge_id, window, cx));
        let subscription =
            cx.subscribe(
                &modal,
                |owner, _modal, event: &LinkAccountEvent, cx| match event {
                    LinkAccountEvent::Close => {
                        owner.link_account = None;
                        cx.notify();
                    }
                },
            );
        self.link_account = Some((modal, subscription));
        cx.notify();
    }

    fn link_account_action(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let summary = &query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx)?.bridge;
        if summary.space_id.is_empty() {
            return None;
        }
        let hub_connected = summary.hub_connected;
        let space_id = summary.space_id.clone();
        let muted = cx.theme().typography.colors.muted;
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(
                Button::new(
                    "inventory-link-account",
                    t("settings:minecraftBridge.linkAccount"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        disabled: !hub_connected,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |modal, _event, window, cx| {
                    modal.open_link_account(space_id.clone(), window, cx)
                })),
            )
            .when(!hub_connected, |row| {
                row.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t("settings:minecraftBridge.hubDisconnected")),
                )
            });
        Some(
            div()
                .child(row)
                .children(
                    self.link_account
                        .as_ref()
                        .map(|(modal, _subscription)| modal.clone()),
                )
                .into_any_element(),
        )
    }

    fn delete_snapshot(&mut self, cx: &mut Context<Self>) {
        let BridgeInventoryTarget::Player {
            space_id,
            minecraft_uuid,
            ..
        } = self.target.clone()
        else {
            return;
        };
        self.deleting = true;
        let rest = self.rest.clone();
        let request_space = space_id.clone();
        let request_uuid = minecraft_uuid.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_player_inventories(&request_space, &request_uuid)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.deleting = false;
                if result.is_ok() {
                    let bridge_id = modal.bridge_id.clone();
                    query_client::remove(
                        &[
                            "bridges",
                            &bridge_id,
                            "inventories",
                            &minecraft_uuid.to_lowercase(),
                        ],
                        cx,
                    );
                    query_client::invalidate(&["bridges", &bridge_id, "inventories", "known"], cx);
                    cx.emit(BridgeInventoryEvent::Close);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Render for BridgeInventoryModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().typography.colors.muted;
        let (link, link_loading) = match &self.target {
            BridgeInventoryTarget::Mine => {
                self.ensure_link(cx);
                (
                    query_client::data::<Option<MinecraftLink>>(&link_key(), cx)
                        .cloned()
                        .flatten(),
                    query_client::state(&link_key(), cx).is_loading(),
                )
            }
            BridgeInventoryTarget::Player { .. } => (None, false),
        };
        if link.is_some() {
            self.link_account = None;
        }
        let needs_link = matches!(self.target, BridgeInventoryTarget::Mine) && link.is_none();
        let (name, minecraft_uuid) = match &self.target {
            BridgeInventoryTarget::Mine => (
                link.as_ref()
                    .map(|link| link.minecraft_name.clone())
                    .unwrap_or_default(),
                link.as_ref().map(|link| link.minecraft_uuid.clone()),
            ),
            BridgeInventoryTarget::Player {
                minecraft_uuid,
                minecraft_name,
                ..
            } => (minecraft_name.clone(), Some(minecraft_uuid.clone())),
        };
        self.sync_subscription(minecraft_uuid.as_deref(), cx);
        if let Some(uuid) = minecraft_uuid.as_deref() {
            self.ensure_inventories(uuid, cx);
        }
        let inventory_state = minecraft_uuid
            .as_deref()
            .map(|uuid| query_client::state(&inventory_key(&self.bridge_id, uuid), cx));
        let inventories: Vec<BridgeInventory> = minecraft_uuid
            .as_deref()
            .and_then(|uuid| {
                query_client::data::<Vec<BridgeInventory>>(
                    &inventory_key(&self.bridge_id, uuid),
                    cx,
                )
            })
            .cloned()
            .unwrap_or_default();
        let is_loading = link_loading
            || inventory_state
                .as_ref()
                .is_some_and(|state| state.is_loading());
        let model = minecraft_uuid.as_deref().and_then(|uuid| {
            crate::components::minecraft::player_model::player_model(
                format!("player-model-{}-{}", self.bridge_id, uuid.to_lowercase()),
                uuid,
                mutualzz_client::bridges::armor_pieces_json(inventories.first()),
                cx.entity_id(),
            )
        });
        let live = minecraft_uuid.as_deref().is_some_and(|uuid| {
            let uuid = uuid.to_lowercase();
            self.client_state
                .read(cx)
                .bridge_chat
                .players_for(&self.bridge_id)
                .iter()
                .any(|player| player.uuid.to_lowercase() == uuid)
        });
        let empty_message = match &self.target {
            BridgeInventoryTarget::Mine if link.is_none() => {
                Some(t("settings:minecraftBridge.inventoryNotLinked"))
            }
            BridgeInventoryTarget::Mine if inventories.is_empty() => {
                Some(t("settings:minecraftBridge.inventoryEmpty"))
            }
            BridgeInventoryTarget::Player { minecraft_name, .. } if inventories.is_empty() => {
                Some(t_args(
                    "settings:minecraftBridge.inventoryEmptyPlayer",
                    &[("name", minecraft_name)],
                ))
            }
            _ => None,
        };
        let detail = query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx).cloned();
        let edits_state = self
            .player_uuid()
            .map(|uuid| crate::stores::bridge_queries::inventory_edits(&self.bridge_id, &uuid, cx));
        let snapshots: Vec<_> = inventories
            .iter()
            .map(|snapshot| {
                let label = bridge_server_label(detail.as_ref(), &snapshot.server_id);
                let (inventory, ender_chest, editing) = match edits_state.as_ref() {
                    Some(state) => self.server_editing(snapshot, state, live, window, cx),
                    None => (
                        snapshot.inventory.clone(),
                        snapshot.ender_chest.clone(),
                        None,
                    ),
                };
                server_inventory(
                    crate::components::minecraft::inventory::ServerInventoryProps {
                        snapshot,
                        inventory: &inventory,
                        ender_chest: &ender_chest,
                        live,
                        server_label: &label,
                        editing,
                    },
                    cx,
                )
            })
            .collect();
        let link_action = (needs_link && !is_loading)
            .then(|| self.link_account_action(cx))
            .flatten();
        let has_content = !inventories.is_empty() || minecraft_uuid.is_some();
        let delete_action = matches!(self.target, BridgeInventoryTarget::Player { .. })
            && !live
            && !inventories.is_empty();
        let confirming = self.confirming;
        let weak = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = weak.update(cx, |_modal, cx| cx.emit(BridgeInventoryEvent::Close));
        });
        Modal::new(
            "bridge-inventory-modal",
            on_close,
            modal_card(false, window, cx)
                .gap(theme_spacing(4.0))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(if name.is_empty() {
                            t("settings:minecraftBridge.inventoryButton")
                        } else {
                            t_args(
                                "settings:minecraftBridge.inventoryTitle",
                                &[("name", &name)],
                            )
                        }),
                )
                .when(delete_action, |card| {
                    card.child(
                        div().flex().flex_row().child(
                            Button::new(
                                "inventory-delete",
                                if confirming {
                                    t("settings:minecraftBridge.inventoryDeleteConfirm")
                                } else {
                                    t("settings:minecraftBridge.inventoryDelete")
                                },
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: if confirming {
                                        Variant::Solid
                                    } else {
                                        Variant::Soft
                                    },
                                    color: Color::Danger.into(),
                                    disabled: self.deleting,
                                    ..button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                |modal, _event, _window, cx| {
                                    if modal.confirming {
                                        modal.delete_snapshot(cx);
                                    } else {
                                        modal.confirming = true;
                                        cx.notify();
                                    }
                                },
                            )),
                        ),
                    )
                })
                .when_some(
                    empty_message.filter(|_message| !is_loading),
                    |card, message| {
                        card.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(message),
                        )
                    },
                )
                .children(link_action)
                .when(has_content, |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(theme_spacing(5.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(4.0))
                                    .children(snapshots),
                            )
                            .children(model),
                    )
                }),
        )
    }
}
