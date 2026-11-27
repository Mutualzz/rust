use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FollowMode, FontWeight, KeyDownEvent, ListAlignment,
    ListScrollEvent, ListState, Subscription, Task, WeakEntity, Window, div, list, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{
    BRIDGE_HISTORY_LIMIT, BRIDGE_OLDER_PAGE_SIZE, BridgeDetail, BridgeFeedEntry, BridgeFeedRow,
    BridgeSummary, build_feed_rows, row_splice,
};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::views::bridge_chat_header::{BridgeChatHeaderProps, bridge_chat_header};
use crate::components::views::bridge_date_separator::bridge_date_separator;
use crate::components::views::bridge_message::{
    BridgeActivityGroupProps, BridgeMessageContext, bridge_activity_group, bridge_message,
};
use crate::routes::authenticated::ChatView;
use crate::stores::bridge_queries::{BRIDGE_LIST_REFETCH_INTERVAL, bridge_key, bridges_key};
use crate::stores::{client_state_store, query_client};

const DETAIL_STALE_TIME: Duration = Duration::from_secs(30);
const ACK_DELAY: Duration = Duration::from_millis(750);
const LOAD_OLDER_THRESHOLD: usize = 3;
const LIST_HEADER_HEIGHT: f32 = 12.0;
const BANNER_RADIUS: f32 = 8.0;
const COMPOSER_RADIUS: f32 = 6.0;
const COMPOSER_ELEVATION: u8 = 1;
const COMPOSER_ELEVATION_EMBOSSED: u8 = 5;
const VIEW_ELEVATION_EMBOSSED: u8 = 3;

pub struct BridgeChatView {
    bridge_id: String,
    rest: RestClient,
    client_state: Entity<ClientState>,
    chat_view: WeakEntity<ChatView>,
    input: Entity<InputState>,
    list_state: ListState,
    rows: Vec<BridgeFeedRow>,
    expanded_groups: HashSet<String>,
    entry_count: usize,
    hub_connected: Option<bool>,
    sending: bool,
    loading_older: bool,
    last_acked: Option<String>,
    ack_task: Option<Task<()>>,
    member_list: Entity<crate::components::views::bridge_member_list::BridgeMemberList>,
    inventory: Option<(
        Entity<crate::components::modals::bridge_inventory_modal::BridgeInventoryModal>,
        Subscription,
    )>,
    _subscriptions: Vec<Subscription>,
    _detail_poll: Task<()>,
}

pub(crate) fn ensure_detail(rest: &RestClient, bridge_id: &str, cx: &mut gpui::App) {
    let rest = rest.clone();
    let fetch_id = bridge_id.to_owned();
    query_client::ensure_finished(
        &bridge_key(bridge_id),
        QueryOptions::stale_after(DETAIL_STALE_TIME),
        move || {
            let rest = rest.clone();
            let bridge_id = fetch_id.clone();
            async move { rest.bridge(&bridge_id).await }
        },
        |detail: BridgeDetail, cx| {
            if let Some(state) = client_state_store::get(cx) {
                state.update(cx, |state, cx| {
                    state
                        .bridge_chat
                        .set_players(&detail.bridge.id, detail.online_players.clone());
                    state
                        .bridge_chat
                        .set_unread(&detail.bridge.id, detail.bridge.unread_state());
                    cx.notify();
                });
            }
            detail
        },
        cx,
    );
}

fn ensure_history(rest: &RestClient, bridge_id: &str, cx: &mut gpui::App) {
    let rest = rest.clone();
    let fetch_id = bridge_id.to_owned();
    query_client::ensure_finished(
        &crate::stores::bridge_queries::bridge_messages_key(bridge_id),
        QueryOptions::default(),
        move || {
            let rest = rest.clone();
            let bridge_id = fetch_id.clone();
            async move {
                let entries = rest
                    .bridge_messages(&bridge_id, BRIDGE_HISTORY_LIMIT, None)
                    .await?;
                Ok((bridge_id, entries))
            }
        },
        |(bridge_id, entries): (String, Vec<BridgeFeedEntry>), cx| {
            if let Some(state) = client_state_store::get(cx) {
                state.update(cx, |state, cx| {
                    state.bridge_chat.hydrate(&bridge_id, entries.clone());
                    cx.notify();
                });
            }
            entries
        },
        cx,
    );
}

impl BridgeChatView {
    pub fn new(
        bridge_id: String,
        rest: RestClient,
        client_state: Entity<ClientState>,
        chat_view: WeakEntity<ChatView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(InputState::new);
        let list_state = ListState::new(0, ListAlignment::Bottom, px(600.0));
        list_state.set_follow_mode(FollowMode::Tail);
        let weak_view = cx.weak_entity();
        list_state.set_scroll_handler(move |event: &ListScrollEvent, _window, cx| {
            if event.visible_range.start <= LOAD_OLDER_THRESHOLD {
                let _ = weak_view.update(cx, |view, cx| view.load_older(cx));
            }
        });
        let subscriptions = vec![cx.observe(&client_state, |view, _state, cx| view.sync(cx))];

        ensure_detail(&rest, &bridge_id, cx);
        ensure_history(&rest, &bridge_id, cx);
        let poll_rest = rest.clone();
        let poll_id = bridge_id.clone();
        let detail_poll = cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(BRIDGE_LIST_REFETCH_INTERVAL)
                    .await;
                if view
                    .update(cx, |_view, cx| {
                        if !crate::main_process::windows::is_main_window_hidden(cx) {
                            ensure_detail(&poll_rest, &poll_id, cx)
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        let member_list = {
            let bridge_id = bridge_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                crate::components::views::bridge_member_list::BridgeMemberList::new(
                    bridge_id,
                    rest,
                    client_state,
                    cx,
                )
            })
        };
        let mut view = Self {
            bridge_id,
            rest,
            client_state,
            chat_view,
            input,
            list_state,
            rows: Vec::new(),
            expanded_groups: HashSet::new(),
            entry_count: 0,
            hub_connected: None,
            sending: false,
            loading_older: false,
            last_acked: None,
            ack_task: None,
            member_list,
            inventory: None,
            _subscriptions: subscriptions,
            _detail_poll: detail_poll,
        };
        view.sync(cx);
        view
    }

    pub(crate) fn open_inventory(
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

    pub fn bridge_id(&self) -> &str {
        &self.bridge_id
    }

    fn entries(&self, cx: &gpui::App) -> Vec<BridgeFeedEntry> {
        self.client_state
            .read(cx)
            .bridge_chat
            .entries_for(&self.bridge_id)
            .to_vec()
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        let rows = build_feed_rows(&entries);
        if let Some((range, count)) = row_splice(&self.rows, &rows) {
            self.list_state.splice(range, count);
        }
        self.rows = rows;
        if entries.len() != self.entry_count {
            self.entry_count = entries.len();
            self.schedule_ack(&entries, cx);
        }
        cx.notify();
    }

    fn schedule_ack(&mut self, entries: &[BridgeFeedEntry], cx: &mut Context<Self>) {
        self.ack_task = None;
        let Some(last) = entries
            .iter()
            .rev()
            .find(|entry| !entry.pending && !entry.failed)
        else {
            return;
        };
        let already_acked = self
            .client_state
            .read(cx)
            .bridge_chat
            .unread_for(&self.bridge_id)
            .and_then(|state| state.last_acked_id.as_deref())
            == Some(last.id.as_str());
        if already_acked || self.last_acked.as_deref() == Some(last.id.as_str()) {
            return;
        }
        let last_id = last.id.clone();
        self.ack_task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(ACK_DELAY).await;
            let _ = view.update(cx, |view, cx| view.send_ack(last_id, cx));
        }));
    }

    fn send_ack(&mut self, last_id: String, cx: &mut Context<Self>) {
        self.last_acked = Some(last_id.clone());
        let bridge_id = self.bridge_id.clone();
        self.client_state.update(cx, |state, _cx| {
            state.bridge_chat.mark_acked(&bridge_id, &last_id)
        });
        query_client::update_data::<BridgeDetail>(
            &bridge_key(&bridge_id),
            |detail| {
                detail.bridge.last_acked_id = Some(last_id.clone());
                detail.bridge.unread = false;
            },
            cx,
        );
        query_client::update_data::<Vec<BridgeSummary>>(
            &bridges_key(),
            |bridges| {
                for bridge in bridges.iter_mut().filter(|bridge| bridge.id == bridge_id) {
                    bridge.last_acked_id = Some(last_id.clone());
                    bridge.unread = false;
                }
            },
            cx,
        );
        let rest = self.rest.clone();
        Tokio::spawn_result(
            cx,
            async move { rest.ack_bridge(&bridge_id, &last_id).await },
        )
        .detach();
    }

    fn detail<'app>(&self, cx: &'app gpui::App) -> Option<&'app BridgeDetail> {
        query_client::data::<BridgeDetail>(&bridge_key(&self.bridge_id), cx)
    }

    fn enqueue(&mut self, content: &str, cx: &mut Context<Self>) {
        let bridge_id = self.bridge_id.clone();
        self.client_state.update(cx, |state, cx| {
            state.bridge_chat.enqueue_send(&bridge_id, content);
            cx.notify();
        });
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let content = self.input.read(cx).text().trim().to_owned();
        if content.is_empty() || self.sending {
            return;
        }
        if self.hub_connected != Some(true) {
            self.enqueue(&content, cx);
            self.input.update(cx, |input, cx| input.clear_content(cx));
            return;
        }
        self.sending = true;
        let rest = self.rest.clone();
        let bridge_id = self.bridge_id.clone();
        let request_content = content.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.send_bridge_chat(&bridge_id, &request_content).await
        });
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                match result {
                    Ok(entry) => view.client_state.update(cx, |state, cx| {
                        state.bridge_chat.add(entry);
                        cx.notify();
                    }),
                    Err(_error) => view.enqueue(&content, cx),
                }
                view.input.update(cx, |input, cx| input.clear_content(cx));
                view.sending = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn flush_queue(&mut self, cx: &mut Context<Self>) {
        let bridge_id = self.bridge_id.clone();
        let queued = self.client_state.update(cx, |state, _cx| {
            state.bridge_chat.take_queue_for(&bridge_id)
        });
        if queued.is_empty() {
            return;
        }
        let rest = self.rest.clone();
        cx.spawn(async move |view, cx| {
            for item in queued {
                let request_rest = rest.clone();
                let request_id = item.bridge_id.clone();
                let request_content = item.content.clone();
                let request = cx.update(|cx| {
                    Tokio::spawn_result(cx, async move {
                        request_rest
                            .send_bridge_chat(&request_id, &request_content)
                            .await
                    })
                });
                let result = request.await;
                let updated = view.update(cx, |view, cx| {
                    view.client_state.update(cx, |state, cx| {
                        match result {
                            Ok(entry) => state.bridge_chat.resolve_pending(
                                &item.local_id,
                                &item.bridge_id,
                                entry,
                            ),
                            Err(_error) => {
                                state.bridge_chat.requeue(item);
                            }
                        }
                        cx.notify();
                    })
                });
                if updated.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn load_older(&mut self, cx: &mut Context<Self>) {
        let state = self.client_state.read(cx);
        if self.loading_older || !state.bridge_chat.has_more(&self.bridge_id) {
            return;
        }
        let Some(oldest_id) = state
            .bridge_chat
            .entries_for(&self.bridge_id)
            .first()
            .map(|entry| entry.id.clone())
        else {
            return;
        };
        self.loading_older = true;
        let rest = self.rest.clone();
        let bridge_id = self.bridge_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.bridge_messages(&bridge_id, BRIDGE_OLDER_PAGE_SIZE, Some(&oldest_id))
                .await
        });
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                if let Ok(older) = result {
                    let bridge_id = view.bridge_id.clone();
                    view.client_state.update(cx, |state, cx| {
                        state.bridge_chat.prepend(&bridge_id, older);
                        cx.notify();
                    });
                }
                view.loading_older = false;
            });
        })
        .detach();
    }

    fn toggle_group(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.expanded_groups.remove(key) {
            self.expanded_groups.insert(key.to_owned());
        }
        if let Some(index) = self.rows.iter().position(|row| row.key() == key) {
            self.list_state.splice(index..index + 1, 1);
        }
        cx.notify();
    }

    fn message_users(&self, entry: &BridgeFeedEntry, cx: &gpui::App) -> HashMap<String, User> {
        let state = self.client_state.read(cx);
        let linked_id = entry
            .linked_user
            .as_ref()
            .map(|user| user.id.clone())
            .or_else(|| entry.user_id.clone());
        let mut users = HashMap::new();
        if let Some(linked_id) = linked_id {
            let user = state.users.get(&linked_id).cloned().or_else(|| {
                state
                    .current_user
                    .as_ref()
                    .filter(|account| account.id == linked_id)
                    .cloned()
            });
            if let Some(user) = user {
                users.insert(linked_id, user);
            }
        }
        users
    }

    fn render_row(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(row) = self.rows.get(index).cloned() else {
            return div().into_any_element();
        };
        let rest = self.rest.clone();
        let element = match &row {
            BridgeFeedRow::Date { at, .. } => bridge_date_separator(*at, cx),
            BridgeFeedRow::Message { entry, header, .. } => {
                let users = self.message_users(entry, cx);
                bridge_message(
                    entry,
                    *header,
                    &BridgeMessageContext {
                        rest: &rest,
                        users: &users,
                    },
                    window,
                    cx,
                )
            }
            BridgeFeedRow::Activity {
                key,
                family,
                entries,
            } => {
                let users = HashMap::new();
                let toggle_view = cx.weak_entity();
                let toggle_key = key.clone();
                bridge_activity_group(
                    BridgeActivityGroupProps {
                        key,
                        family: *family,
                        entries,
                        expanded: self.expanded_groups.contains(key),
                        on_toggle: Rc::new(move |_window, cx| {
                            let _ = toggle_view
                                .update(cx, |view, cx| view.toggle_group(&toggle_key, cx));
                        }),
                    },
                    &BridgeMessageContext {
                        rest: &rest,
                        users: &users,
                    },
                    window,
                    cx,
                )
            }
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .when(index == 0, |column| {
                column.child(div().h(px(LIST_HEADER_HEIGHT)))
            })
            .child(element)
            .into_any_element()
    }

    fn sync_hub(&mut self, hub_connected: bool, cx: &mut Context<Self>) {
        if self.hub_connected == Some(hub_connected) {
            return;
        }
        self.hub_connected = Some(hub_connected);
        let placeholder = if hub_connected {
            t("settings:minecraftBridge.liveSendPlaceholder")
        } else {
            t("settings:minecraftBridge.queueSendPlaceholder")
        };
        self.input.update(cx, |input, cx| {
            input.set_placeholder(Some(placeholder.into()), cx)
        });
        if hub_connected {
            self.flush_queue(cx);
        }
    }
}

impl Render for BridgeChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let detail = self.detail(cx).cloned();
        let hub_connected = detail
            .as_ref()
            .is_some_and(|detail| detail.bridge.hub_connected);
        self.sync_hub(hub_connected, cx);

        let text_colors = cx.theme().typography.colors;
        let container = paper(
            PaperProps {
                elevation: paper::embossed(VIEW_ELEVATION_EMBOSSED, 0),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .border_l_0()
        .border_r_0()
        .border_b_0();

        let detail_state = query_client::state(&bridge_key(&self.bridge_id), cx);
        if detail.is_none() && detail_state.is_settled() {
            return container.child(
                div().p(theme_spacing(4.0)).child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(text_colors.muted)
                        .child(t("settings:minecraftBridge.selectBridgeFirst")),
                ),
            );
        }

        let name = detail
            .as_ref()
            .map(|detail| detail.bridge.name.clone())
            .unwrap_or_else(|| t("settings:minecraftBridge.liveTitle"));
        let welcome_name = detail
            .as_ref()
            .map(|detail| detail.bridge.name.clone())
            .unwrap_or_default();
        let online_count = self
            .client_state
            .read(cx)
            .bridge_chat
            .players_for(&self.bridge_id)
            .len();
        let member_list_visible = self
            .chat_view
            .upgrade()
            .is_some_and(|chat| chat.read(cx).member_list_visible(cx));
        let toggle_chat = self.chat_view.clone();
        let header = bridge_chat_header(
            BridgeChatHeaderProps {
                name,
                online_count,
                hub_connected,
                role: detail.as_ref().and_then(|detail| detail.bridge.role),
                member_list_visible,
                on_open_inventory: {
                    let inventory_view = cx.weak_entity();
                    Rc::new(move |_window, cx| {
                        let _ = inventory_view.update(cx, |view, cx| {
                            view.open_inventory(
                                crate::components::modals::bridge_inventory_modal::BridgeInventoryTarget::Mine,
                                cx,
                            )
                        });
                    })
                },
                on_toggle_member_list: Rc::new(move |_window, cx| {
                    let _ = toggle_chat.update(cx, |chat, cx| chat.toggle_member_list(cx));
                }),
            },
            cx,
        );

        let banner = (!hub_connected).then(|| {
            paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    color: ColorValue::Theme(Color::Warning),
                    ..paper::default_props()
                },
                cx,
            )
            .mx(theme_spacing(1.5))
            .mt(theme_spacing(1.0))
            .px(theme_spacing(1.5))
            .py(theme_spacing(1.0))
            .rounded(px(BANNER_RADIUS))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:minecraftBridge.hubWaitingBanner")),
            )
        });

        let feed: AnyElement = if self.rows.is_empty() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(theme_spacing(1.0))
                .p(theme_spacing(2.5))
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .font_weight(FontWeight::BOLD)
                        .child(t_args(
                            "settings:minecraftBridge.liveWelcomeTitle",
                            &[("name", &welcome_name)],
                        )),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.muted)
                        .child(if hub_connected {
                            t("settings:minecraftBridge.liveEmpty")
                        } else {
                            t("settings:minecraftBridge.hubWaitingBanner")
                        }),
                )
                .into_any_element()
        } else {
            list(self.list_state.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_w_0()
                .into_any_element()
        };

        let composer = div()
            .flex()
            .flex_none()
            .min_w_0()
            .p(theme_spacing(1.25))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "enter" && !event.keystroke.modifiers.shift {
                    cx.stop_propagation();
                    view.send(cx);
                }
            }))
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(COMPOSER_ELEVATION_EMBOSSED, COMPOSER_ELEVATION),
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .w_full()
                .min_w_0()
                .px(theme_spacing(1.5))
                .py(theme_spacing(0.75))
                .rounded(px(COMPOSER_RADIUS))
                .child(div().flex_1().min_w_0().child(Input::new(
                    "bridge-composer",
                    &self.input,
                    InputProps {
                        variant: Variant::Plain,
                        full_width: true,
                        disabled: self.sending,
                        ..InputProps::default()
                    },
                ))),
            );

        container
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .children(banner)
                            .child(feed)
                            .child(composer),
                    )
                    .when(member_list_visible, |row| {
                        row.child(self.member_list.clone())
                    }),
            )
            .children(
                self.inventory
                    .as_ref()
                    .map(|(modal, _subscription)| modal.clone()),
            )
    }
}
