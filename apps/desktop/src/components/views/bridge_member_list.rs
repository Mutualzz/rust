use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, ListAlignment, ListScrollEvent,
    ListState, SharedString, Subscription, Task, Window, div, list, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{
    BridgeDetail, BridgeKnownPlayers, BridgeOnlinePlayer, BridgePlayerRow, BridgeServerStatus,
    PlayerModerationAction, build_player_rows, local_time, row_splice,
};
use mutualzz_client::permissions::{
    PERMISSION_BAN_MINECRAFT_PLAYERS, PERMISSION_KICK_MINECRAFT_PLAYERS,
    PERMISSION_MANAGE_MINECRAFT_INVENTORIES, has_minecraft_permission,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    PaperVariant, Popover, PopoverPlacement, PopoverProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing,
};

use crate::components::button;
use crate::components::minecraft::minecraft_avatar::minecraft_avatar;
use crate::components::modals::player_moderation_modal::{
    PlayerModerationEvent, PlayerModerationModal, PlayerModerationTarget,
};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::components::views::bridge_server_card::bridge_server_card;
use crate::stores::bridge_queries::bridge_key;
use crate::stores::query_client;

const LIST_WIDTH: f32 = 240.0;
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(300);
const COPIED_RESET: Duration = Duration::from_millis(1500);
const ROW_PADDING_BOTTOM: f32 = 2.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_AVATAR_SIZE: f32 = 28.0;
const POPOUT_AVATAR_SIZE: f32 = 40.0;
const POPOUT_RADIUS: f32 = 10.0;
const POPOUT_MIN_WIDTH: f32 = 220.0;
const POPOUT_MAX_WIDTH: f32 = 280.0;
const POPOUT_ELEVATION: i8 = 2;
const POPOUT_ELEVATION_EMBOSSED: i8 = 5;
const DIMMED_OPACITY: f32 = 0.5;
const LOAD_MORE_THRESHOLD: usize = 3;
const LAST_SEEN_FORMAT: &str = "M/D/YYYY, h:mm:ss A";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopiedKind {
    Name,
    Uuid,
}

#[derive(Debug, Clone, PartialEq)]
enum ListRow {
    ServerCard {
        statuses: Vec<BridgeServerStatus>,
        players: Vec<BridgeOnlinePlayer>,
    },
    Player(BridgePlayerRow),
}

pub struct BridgeMemberList {
    bridge_id: String,
    rest: RestClient,
    client_state: Entity<ClientState>,
    search_input: Entity<InputState>,
    search: String,
    copied: Option<CopiedKind>,
    list_state: ListState,
    rows: Vec<ListRow>,
    loading_more: bool,
    search_task: Option<Task<()>>,
    copied_task: Option<Task<()>>,
    moderation: Option<(Entity<PlayerModerationModal>, Subscription)>,
    inventory: Option<(
        Entity<crate::components::modals::bridge_inventory_modal::BridgeInventoryModal>,
        Subscription,
    )>,
    _subscriptions: Vec<Subscription>,
}

fn known_key(bridge_id: &str, search: &str) -> QueryKey {
    QueryKey::new(["bridges", bridge_id, "inventories", "known", search])
}

impl BridgeMemberList {
    pub fn new(
        bridge_id: String,
        rest: RestClient,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.playersSearch"))
        });
        let list_state = ListState::new(0, ListAlignment::Top, px(400.0));
        let weak_list = cx.weak_entity();
        list_state.set_scroll_handler(move |event: &ListScrollEvent, _window, cx| {
            let _ = weak_list.update(cx, |member_list, cx| {
                if event.visible_range.end + LOAD_MORE_THRESHOLD >= member_list.rows.len() {
                    member_list.load_more(cx);
                }
            });
        });
        let subscriptions = vec![
            cx.subscribe(
                &search_input,
                |member_list, _input, _event: &InputStateEvent, cx| member_list.debounce_search(cx),
            ),
            cx.observe(&client_state, |_member_list, _state, cx| cx.notify()),
        ];
        Self {
            bridge_id,
            rest,
            client_state,
            search_input,
            search: String::new(),
            copied: None,
            list_state,
            rows: Vec::new(),
            loading_more: false,
            search_task: None,
            copied_task: None,
            moderation: None,
            inventory: None,
            _subscriptions: subscriptions,
        }
    }

    fn debounce_search(&mut self, cx: &mut Context<Self>) {
        self.search_task = Some(cx.spawn(async move |member_list, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = member_list.update(cx, |member_list, cx| {
                member_list.search = member_list.search_input.read(cx).text().trim().to_owned();
                cx.notify();
            });
        }));
    }

    fn space_id(&self, cx: &App) -> Option<String> {
        let detail = query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx)?;
        (!detail.bridge.space_id.is_empty()).then(|| detail.bridge.space_id.clone())
    }

    fn space_id_with_any(&self, permissions: &[u64], cx: &App) -> Option<String> {
        self.space_id(cx).filter(|space_id| {
            let own_permissions = self.client_state.read(cx).own_space_permissions(space_id);
            permissions
                .iter()
                .any(|permission| has_minecraft_permission(own_permissions, *permission))
        })
    }

    fn known_space_id(&self, cx: &App) -> Option<String> {
        self.space_id_with_any(
            &[
                PERMISSION_MANAGE_MINECRAFT_INVENTORIES,
                PERMISSION_BAN_MINECRAFT_PLAYERS,
            ],
            cx,
        )
    }

    fn can_act_on(&self, player: &BridgeOnlinePlayer, permission: u64, cx: &App) -> bool {
        self.space_id(cx).is_some_and(|space_id| {
            self.client_state.read(cx).can_act_on_minecraft_player(
                &space_id,
                permission,
                player.linked_user.as_ref().map(|user| user.id.as_str()),
            )
        })
    }

    fn ensure_known(&self, cx: &mut Context<Self>) {
        let Some(space_id) = self.known_space_id(cx) else {
            return;
        };
        let rest = self.rest.clone();
        let search = self.search.clone();
        let key = known_key(&self.bridge_id, &self.search);
        let count_key = key.clone();
        query_client::ensure_finished_with_app(
            &key,
            QueryOptions::default(),
            move |cx| {
                let loaded_pages = query_client::data::<BridgeKnownPlayers>(&count_key, cx)
                    .map_or(1, |known| known.pages.len().max(1));
                let rest = rest.clone();
                let space_id = space_id.clone();
                let search = search.clone();
                async move {
                    let mut pages = Vec::new();
                    for index in 0..loaded_pages {
                        let page = rest
                            .known_bridge_players(
                                &space_id,
                                index * mutualzz_client::bridges::KNOWN_PLAYERS_PAGE_SIZE,
                                &search,
                            )
                            .await?;
                        let has_more = page.has_more;
                        pages.push(page);
                        if !has_more {
                            break;
                        }
                    }
                    Ok(BridgeKnownPlayers { pages })
                }
            },
            |known, _cx| known,
            cx,
        );
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.loading_more {
            return;
        }
        let Some(space_id) = self.known_space_id(cx) else {
            return;
        };
        let key = known_key(&self.bridge_id, &self.search);
        let Some(offset) = query_client::data::<BridgeKnownPlayers>(&key, cx)
            .and_then(BridgeKnownPlayers::next_offset)
        else {
            return;
        };
        self.loading_more = true;
        let rest = self.rest.clone();
        let search = self.search.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.known_bridge_players(&space_id, offset, &search).await
        });
        cx.spawn(async move |member_list, cx| {
            let result = request.await;
            let _ = member_list.update(cx, |member_list, cx| {
                if let Ok(page) = result {
                    query_client::update_data::<BridgeKnownPlayers>(
                        &key,
                        |known| {
                            if known.next_offset() == Some(offset) {
                                known.pages.push(page);
                            }
                        },
                        cx,
                    );
                }
                member_list.loading_more = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn copy(&mut self, value: String, kind: CopiedKind, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        self.copied = Some(kind);
        self.copied_task = Some(cx.spawn(async move |member_list, cx| {
            cx.background_executor().timer(COPIED_RESET).await;
            let _ = member_list.update(cx, |member_list, cx| {
                member_list.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn linked_user(&self, player: &BridgeOnlinePlayer, cx: &App) -> Option<User> {
        let linked_id = player.linked_user.as_ref()?.id.as_str();
        self.client_state.read(cx).users.get(linked_id).cloned()
    }

    fn open_moderation(
        &mut self,
        action: PlayerModerationAction,
        minecraft_uuid: String,
        minecraft_name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(space_id) = self.space_id(cx) else {
            return;
        };
        let rest = self.rest.clone();
        let target = PlayerModerationTarget {
            space_id,
            bridge_id: self.bridge_id.clone(),
            action,
            minecraft_uuid,
            minecraft_name,
        };
        let modal = cx.new(|cx| PlayerModerationModal::new(rest, target, cx));
        let subscription = cx.subscribe(
            &modal,
            |member_list, _modal, event: &PlayerModerationEvent, cx| match event {
                PlayerModerationEvent::Close => {
                    member_list.moderation = None;
                    cx.notify();
                }
            },
        );
        self.moderation = Some((modal, subscription));
        cx.notify();
    }

    fn open_inventory(
        &mut self,
        target: crate::components::modals::bridge_inventory_modal::BridgeInventoryTarget,
        cx: &mut Context<Self>,
    ) {
        use crate::components::modals::bridge_inventory_modal::{
            BridgeInventoryEvent, BridgeInventoryModal,
        };
        let rest = self.rest.clone();
        let bridge_id = self.bridge_id.clone();
        let client_state = self.client_state.clone();
        let modal =
            cx.new(|cx| BridgeInventoryModal::new(rest, bridge_id, target, client_state, cx));
        let subscription = cx.subscribe(
            &modal,
            |owner, _modal, event: &BridgeInventoryEvent, cx| match event {
                BridgeInventoryEvent::Close => {
                    owner.inventory = None;
                    cx.notify();
                }
            },
        );
        self.inventory = Some((modal, subscription));
        cx.notify();
    }

    fn moderation_actions(
        &self,
        player: &BridgeOnlinePlayer,
        online: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let can_ban = self.can_act_on(player, PERMISSION_BAN_MINECRAFT_PLAYERS, cx);
        let can_kick = online
            && self.can_act_on(player, PERMISSION_KICK_MINECRAFT_PLAYERS, cx)
            && query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx)
                .is_some_and(|detail| detail.moderation_servers.contains(&player.server_id));
        if !can_kick && !can_ban {
            return None;
        }
        let button = |id: String, label: String, color: Color| {
            Button::new(
                SharedString::from(id),
                label,
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: color.into(),
                    ..button::default_props()
                },
            )
        };
        let kick_uuid = player.uuid.clone();
        let kick_name = player.name.clone();
        let ban_uuid = player.uuid.clone();
        let ban_name = player.name.clone();
        Some(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.75))
                .when(can_kick, |row| {
                    row.child(
                        button(
                            format!("bridge-kick-{}", player.uuid),
                            t("settings:minecraftBridge.kickFromServer"),
                            Color::Warning,
                        )
                        .on_click(cx.listener(
                            move |member_list, _event, _window, cx| {
                                member_list.open_moderation(
                                    PlayerModerationAction::Kick,
                                    kick_uuid.clone(),
                                    kick_name.clone(),
                                    cx,
                                )
                            },
                        )),
                    )
                })
                .when(can_ban, |row| {
                    row.child(
                        button(
                            format!("bridge-ban-{}", player.uuid),
                            t("settings:minecraftBridge.ban"),
                            Color::Danger,
                        )
                        .on_click(cx.listener(
                            move |member_list, _event, _window, cx| {
                                member_list.open_moderation(
                                    PlayerModerationAction::Ban,
                                    ban_uuid.clone(),
                                    ban_name.clone(),
                                    cx,
                                )
                            },
                        )),
                    )
                })
                .into_any_element(),
        )
    }

    fn player_popout(
        &self,
        player: &BridgeOnlinePlayer,
        last_seen_at: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let actions = self.moderation_actions(player, last_seen_at.is_none(), cx);
        let inventory_space_id =
            self.space_id_with_any(&[PERMISSION_MANAGE_MINECRAFT_INVENTORIES], cx);
        let inventory_button = inventory_space_id.map(|space_id| {
            let target =
                crate::components::modals::bridge_inventory_modal::BridgeInventoryTarget::Player {
                    space_id,
                    minecraft_uuid: player.uuid.clone(),
                    minecraft_name: player.name.clone(),
                };
            Button::new(
                SharedString::from(format!("bridge-view-inventory-{}", player.uuid)),
                t("settings:minecraftBridge.inventoryView"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: Color::Primary.into(),
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |member_list, _event, _window, cx| {
                member_list.open_inventory(target.clone(), cx)
            }))
        });
        let text_colors = cx.theme().typography.colors;
        let linked = self.linked_user(player, cx);
        let avatar = match linked.as_ref() {
            Some(user) => user_avatar(Some(user), &self.rest, POPOUT_AVATAR_SIZE, false, cx)
                .into_any_element(),
            None => minecraft_avatar(Some(&player.uuid), POPOUT_AVATAR_SIZE, cx),
        };
        let linked_name = player.linked_user.as_ref().map(|linked_user| {
            linked_user
                .global_name
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| linked_user.username.clone())
        });
        let last_seen = last_seen_at
            .and_then(local_time)
            .map(|time| mutualzz_client::date_format::format_date(LAST_SEEN_FORMAT, &time));
        let copy_button = |id: String,
                           kind: CopiedKind,
                           label_key: &str,
                           value: String,
                           cx: &mut Context<Self>| {
            let label = if self.copied == Some(kind) {
                t("settings:minecraftBridge.copied")
            } else {
                t(label_key)
            };
            Button::new(
                SharedString::from(id),
                label,
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |member_list, _event, _window, cx| {
                cx.stop_propagation();
                member_list.copy(value.clone(), kind, cx);
            }))
        };
        let copy_name = copy_button(
            format!("bridge-copy-name-{}", player.uuid),
            CopiedKind::Name,
            "settings:minecraftBridge.copyName",
            player.name.clone(),
            cx,
        );
        let copy_uuid = copy_button(
            format!("bridge-copy-uuid-{}", player.uuid),
            CopiedKind::Uuid,
            "settings:minecraftBridge.copyUuid",
            player.uuid.clone(),
            cx,
        );
        paper(
            PaperProps {
                elevation: paper::embossed(POPOUT_ELEVATION_EMBOSSED, POPOUT_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(1.0))
        .p(theme_spacing(1.5))
        .rounded(px(POPOUT_RADIUS))
        .min_w(px(POPOUT_MIN_WIDTH))
        .max_w(px(POPOUT_MAX_WIDTH))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(avatar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::BOLD)
                                .child(player.name.clone()),
                        )
                        .when_some(linked_name, |column, name| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(text_colors.muted)
                                    .child(t_args(
                                        "settings:minecraftBridge.linkedMutualzz",
                                        &[("name", &name)],
                                    )),
                            )
                        })
                        .when_some(last_seen, |column, time| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(text_colors.muted)
                                    .child(t_args(
                                        "settings:minecraftBridge.playersLastSeen",
                                        &[("time", &time)],
                                    )),
                            )
                        }),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.muted)
                .child(player.uuid.clone()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.75))
                .child(copy_name)
                .child(copy_uuid),
        )
        .children(inventory_button)
        .children(actions)
        .into_any_element()
    }

    fn player_row(
        &self,
        player: &BridgeOnlinePlayer,
        dimmed: bool,
        last_seen_at: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let avatar = match self.linked_user(player, cx) {
            Some(user) => {
                user_avatar(Some(&user), &self.rest, ROW_AVATAR_SIZE, false, cx).into_any_element()
            }
            None => minecraft_avatar(Some(&player.uuid), ROW_AVATAR_SIZE, cx),
        };
        let trigger = paper(
            PaperProps {
                variant: PaperVariant::Plain,
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.25))
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.75))
        .rounded(px(ROW_RADIUS))
        .w_full()
        .cursor_pointer()
        .when(dimmed, |row| row.opacity(DIMMED_OPACITY))
        .child(avatar)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::BodySm)
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(player.name.clone()),
        );
        let popout = self.player_popout(player, last_seen_at, cx);
        Popover::new(
            SharedString::from(format!(
                "bridge-player-{}-{}",
                if dimmed { "offline" } else { "online" },
                player.uuid
            )),
            PopoverProps {
                variant: PaperVariant::Plain,
                elevation: 0,
                placement: Some(PopoverPlacement::Left),
                close_on_click_outside: true,
                close_on_interact: true,
                full_width: true,
                padding: px(0.0),
                ..PopoverProps::default()
            },
        )
        .trigger(trigger)
        .child(popout)
        .into_any_element()
    }

    fn render_row(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(row) = self.rows.get(index).cloned() else {
            return div().into_any_element();
        };
        let muted = cx.theme().typography.colors.muted;
        let element = match &row {
            ListRow::ServerCard { players, .. } => {
                let detail = query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx);
                return bridge_server_card(detail, players, cx)
                    .unwrap_or_else(|| div().into_any_element());
            }
            ListRow::Player(BridgePlayerRow::OnlineHeading(count)) => div()
                .px(theme_spacing(1.0))
                .mb(theme_spacing(1.0))
                .typography(TypographyLevel::LabelXs)
                .child(t_count(
                    "settings:minecraftBridge.onlineCount",
                    *count as i64,
                    &[],
                ))
                .into_any_element(),
            ListRow::Player(BridgePlayerRow::OfflineHeading(count)) => div()
                .px(theme_spacing(1.0))
                .mt(theme_spacing(6.0))
                .mb(theme_spacing(1.0))
                .typography(TypographyLevel::LabelXs)
                .child(t_count(
                    "settings:minecraftBridge.offlineCount",
                    *count as i64,
                    &[],
                ))
                .into_any_element(),
            ListRow::Player(BridgePlayerRow::Empty) => div()
                .px(theme_spacing(1.0))
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:minecraftBridge.playersNoResults"))
                .into_any_element(),
            ListRow::Player(BridgePlayerRow::Online(player)) => {
                self.player_row(player, false, None, cx)
            }
            ListRow::Player(BridgePlayerRow::Offline(known)) => {
                let player = BridgeOnlinePlayer {
                    uuid: known.minecraft_uuid.clone(),
                    name: known.minecraft_name.clone(),
                    server_id: known.servers.first().cloned().unwrap_or_default(),
                    linked_user: None,
                };
                self.player_row(&player, true, known.last_seen_at.as_deref(), cx)
            }
        };
        div()
            .pb(px(ROW_PADDING_BOTTOM))
            .child(element)
            .into_any_element()
    }

    fn sync_rows(&mut self, cx: &mut Context<Self>) {
        let known =
            query_client::data::<BridgeKnownPlayers>(&known_key(&self.bridge_id, &self.search), cx)
                .cloned();
        let players = self
            .client_state
            .read(cx)
            .bridge_chat
            .players_for(&self.bridge_id)
            .to_vec();
        let statuses = query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx)
            .map(|detail| detail.server_statuses.clone())
            .unwrap_or_default();
        let rows: Vec<ListRow> = std::iter::once(ListRow::ServerCard {
            statuses,
            players: players.clone(),
        })
        .chain(
            build_player_rows(&players, known.as_ref(), &self.search)
                .into_iter()
                .map(ListRow::Player),
        )
        .collect();
        if let Some((range, count)) = row_splice(&self.rows, &rows) {
            self.list_state.splice(range, count);
        }
        self.rows = rows;
    }
}

impl Render for BridgeMemberList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_known(cx);
        self.sync_rows(cx);
        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .flex_none()
        .w(px(LIST_WIDTH))
        .h_full()
        .overflow_x_hidden()
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .px(theme_spacing(2.0))
        .py(theme_spacing(2.0))
        .child(
            div().mb(theme_spacing(3.0)).child(
                Input::new(
                    "bridge-player-search",
                    &self.search_input,
                    InputProps {
                        size: SizeValue::Size(Size::Sm),
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::MagnifyingGlass)),
            ),
        )
        .child(
            list(self.list_state.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_h_0(),
        )
        .children(
            self.moderation
                .as_ref()
                .map(|(modal, _subscription)| modal.clone()),
        )
        .children(
            self.inventory
                .as_ref()
                .map(|(modal, _subscription)| modal.clone()),
        )
    }
}
