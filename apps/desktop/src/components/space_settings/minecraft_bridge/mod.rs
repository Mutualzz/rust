mod bridges_tab;
mod discord_tab;
mod link_tab;
mod modals;
mod parts;
mod voice_tab;

use std::collections::HashMap;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, ScrollHandle, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{
    BridgeMembers, BridgeSettingsTab, BridgeSummary, MinecraftLink, PluginConfig,
    SpaceBridgeDetail, sanitize_server_id, select_bridge,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient, rest_message};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, InputState, InputStateEvent, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::stores::query_client;

use parts::{checklist_item, settings_tab};

const COPIED_RESET: Duration = Duration::from_millis(2000);
const LINK_LIST_REFETCH: Duration = Duration::from_secs(15);
const MEMBERS_REFETCH: Duration = Duration::from_secs(60);
const MEMBERS_SEARCH_DEBOUNCE: Duration = Duration::from_millis(300);
const CHECKLIST_RADIUS: f32 = 10.0;
const MEMBERS_LOAD_MORE_DISTANCE: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CopiedSetting {
    Config,
    Template,
    Code,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BridgeSettingsModal {
    Create,
    Delete { bridge_id: String, name: String },
    Leave { bridge_id: String, name: String },
    Unlink { name: String, uuid: String },
}

pub struct MinecraftBridgeSettings {
    space_id: String,
    rest: RestClient,
    client_state: Entity<ClientState>,
    tab: BridgeSettingsTab,
    selected_bridge_id: Option<String>,
    fresh_config: Option<PluginConfig>,
    bind_server_id: String,
    error: Option<String>,
    modal: Option<BridgeSettingsModal>,
    modal_pending: bool,
    modal_error: Option<String>,
    create_name: Entity<InputState>,
    create_server_id: Entity<InputState>,
    rename_input: Entity<InputState>,
    rename_source: Option<(String, String)>,
    server_drafts: HashMap<String, Entity<InputState>>,
    server_draft_sources: HashMap<String, String>,
    saving_server: Option<String>,
    renaming: bool,
    archiving: bool,
    rotating: bool,
    copied: Option<CopiedSetting>,
    copied_task: Option<Task<()>>,
    members_search: Entity<InputState>,
    members_query: String,
    members_search_task: Option<Task<()>>,
    members_scroll: ScrollHandle,
    loading_more_members: bool,
    last_detail_id: Option<String>,
    bind_server_input: Entity<InputState>,
    bind_input_source: Option<String>,
    guild_input: Entity<InputState>,
    channel_input: Entity<InputState>,
    discord_form_source: Option<(String, String, usize)>,
    binding_discord: bool,
    unbinding_discord: bool,
    voice_server_input: Entity<InputState>,
    voice_input_source: Option<String>,
    voice_placeholder: Option<String>,
    room_input: Entity<InputState>,
    voice_space_id: String,
    voice_channel_id: String,
    voice_form_source: Option<(String, String, String, usize)>,
    binding_voice: bool,
    unbinding_voice: bool,
    generated_code: Option<String>,
    redeem_input: Entity<InputState>,
    generating_code: bool,
    redeeming_code: bool,
    link_poll: Option<Task<()>>,
    _members_poll: Task<()>,
    moderation: Option<(
        Entity<crate::components::modals::player_moderation_modal::PlayerModerationModal>,
        Subscription,
    )>,
    unbanning: Option<String>,
    _subscriptions: Vec<Subscription>,
}

fn list_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge", "list"])
}

fn detail_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge"])
}

fn link_key() -> QueryKey {
    QueryKey::new(["me", "bridges", "link"])
}

fn members_key(space_id: &str, search: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge", "members", search])
}

impl MinecraftBridgeSettings {
    pub fn new(
        space_id: String,
        rest: RestClient,
        client_state: Entity<ClientState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let create_name = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.namePlaceholder"))
        });
        let create_server_id = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.serverIdPlaceholder"))
        });
        let rename_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.renamePlaceholder"))
        });
        let members_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.membersSearch"))
        });
        let bind_server_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.serverIdPlaceholder"))
        });
        let guild_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.guildIdPlaceholder"))
        });
        let channel_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.channelIdPlaceholder"))
        });
        let strip_spaces = |_settings: &mut Self,
                            input: &Entity<InputState>,
                            _event: &InputStateEvent,
                            window: &mut Window,
                            cx: &mut Context<Self>| {
            let text = input.read(cx).text().to_owned();
            let stripped = mutualzz_client::bridges::strip_whitespace(&text);
            if stripped != text {
                input.update(cx, |input, cx| input.set_content(stripped, window, cx));
            }
            cx.notify();
        };
        let voice_server_input = cx.new(InputState::new);
        let redeem_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.redeemPlaceholder"))
        });
        let room_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(voice_tab::DEFAULT_VOICE_ROOM));
        room_input.update(cx, |input, cx| {
            input.set_content(voice_tab::DEFAULT_VOICE_ROOM, window, cx)
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &bind_server_input,
                window,
                |settings, input, _event: &InputStateEvent, window, cx| {
                    let text = input.read(cx).text().to_owned();
                    let sanitized = sanitize_server_id(&text);
                    if sanitized != text {
                        input.update(cx, |input, cx| {
                            input.set_content(sanitized.clone(), window, cx)
                        });
                    }
                    settings.bind_server_id = sanitized.clone();
                    settings.bind_input_source = Some(sanitized);
                    cx.notify();
                },
            ),
            cx.subscribe_in(&guild_input, window, strip_spaces),
            cx.subscribe_in(
                &redeem_input,
                window,
                |_settings, input, _event: &InputStateEvent, window, cx| {
                    let text = input.read(cx).text().to_owned();
                    let upper = text.to_uppercase();
                    if upper != text {
                        input.update(cx, |input, cx| input.set_content(upper, window, cx));
                    }
                    cx.notify();
                },
            ),
            cx.subscribe_in(
                &voice_server_input,
                window,
                |settings, input, _event: &InputStateEvent, window, cx| {
                    let text = input.read(cx).text().to_owned();
                    let sanitized = sanitize_server_id(&text);
                    if sanitized != text {
                        input.update(cx, |input, cx| {
                            input.set_content(sanitized.clone(), window, cx)
                        });
                    }
                    settings.bind_server_id = sanitized.clone();
                    settings.voice_input_source = Some(sanitized);
                    cx.notify();
                },
            ),
            cx.subscribe_in(
                &room_input,
                window,
                |_settings, input, _event: &InputStateEvent, window, cx| {
                    let text = input.read(cx).text().to_owned();
                    let sanitized = sanitize_server_id(&text);
                    if sanitized != text {
                        input.update(cx, |input, cx| input.set_content(sanitized, window, cx));
                    }
                    cx.notify();
                },
            ),
            cx.subscribe_in(&channel_input, window, strip_spaces),
            cx.subscribe_in(
                &create_server_id,
                window,
                |_settings, input, _event: &InputStateEvent, window, cx| {
                    let text = input.read(cx).text().to_owned();
                    let sanitized = sanitize_server_id(&text);
                    if sanitized != text {
                        input.update(cx, |input, cx| input.set_content(sanitized, window, cx));
                    }
                },
            ),
            cx.subscribe(
                &create_name,
                |_settings, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &rename_input,
                |_settings, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &members_search,
                |settings, _input, _event: &InputStateEvent, cx| {
                    settings.debounce_members_search(cx)
                },
            ),
        ];
        let members_poll = {
            let poll_space_id = space_id.clone();
            cx.spawn(async move |settings, cx| {
                loop {
                    cx.background_executor().timer(MEMBERS_REFETCH).await;
                    let polled = settings.update(cx, |_settings, cx| {
                        if !crate::main_process::windows::is_main_window_hidden(cx) {
                            query_client::invalidate(
                                &["space", &poll_space_id, "bridge", "members"],
                                cx,
                            )
                        }
                    });
                    if polled.is_err() {
                        break;
                    }
                }
            })
        };
        Self {
            space_id,
            rest,
            client_state,
            tab: BridgeSettingsTab::Bridges,
            selected_bridge_id: None,
            fresh_config: None,
            bind_server_id: String::new(),
            error: None,
            modal: None,
            modal_pending: false,
            modal_error: None,
            create_name,
            create_server_id,
            rename_input,
            rename_source: None,
            server_drafts: HashMap::new(),
            server_draft_sources: HashMap::new(),
            saving_server: None,
            renaming: false,
            archiving: false,
            rotating: false,
            copied: None,
            copied_task: None,
            members_search,
            members_query: String::new(),
            members_search_task: None,
            members_scroll: ScrollHandle::new(),
            loading_more_members: false,
            last_detail_id: None,
            bind_server_input,
            bind_input_source: None,
            guild_input,
            channel_input,
            discord_form_source: None,
            binding_discord: false,
            unbinding_discord: false,
            voice_server_input,
            voice_input_source: None,
            voice_placeholder: None,
            room_input,
            voice_space_id: String::new(),
            voice_channel_id: String::new(),
            voice_form_source: None,
            binding_voice: false,
            unbinding_voice: false,
            generated_code: None,
            redeem_input,
            generating_code: false,
            redeeming_code: false,
            link_poll: None,
            _members_poll: members_poll,
            moderation: None,
            unbanning: None,
            _subscriptions: subscriptions,
        }
    }

    fn ensure_queries(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure(
            &list_key(&self.space_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move {
                    Ok(match rest.space_bridge(&space_id).await {
                        Ok(detail) => vec![detail],
                        Err(_error) => Vec::<SpaceBridgeDetail>::new(),
                    })
                }
            },
            cx,
        );
        if !self.bridges(cx).is_empty() {
            let rest = self.rest.clone();
            let space_id = self.space_id.clone();
            query_client::ensure(
                &detail_key(&self.space_id),
                QueryOptions::default(),
                move || {
                    let rest = rest.clone();
                    let space_id = space_id.clone();
                    async move { rest.space_bridge(&space_id).await }
                },
                cx,
            );
        }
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

    fn ensure_members(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let search = self.members_query.clone();
        let key = members_key(&self.space_id, &self.members_query);
        let count_key = key.clone();
        query_client::ensure_finished_with_app(
            &key,
            QueryOptions::default(),
            move |cx| {
                let loaded_pages = query_client::data::<BridgeMembers>(&count_key, cx)
                    .map_or(1, |members| members.pages.len().max(1));
                let rest = rest.clone();
                let space_id = space_id.clone();
                let search = search.clone();
                async move {
                    let mut pages = Vec::new();
                    for index in 0..loaded_pages {
                        let page = rest
                            .space_bridge_members(
                                &space_id,
                                index * mutualzz_client::bridges::BRIDGE_MEMBERS_PAGE_SIZE,
                                &search,
                            )
                            .await?;
                        let has_more = page.has_more;
                        pages.push(page);
                        if !has_more {
                            break;
                        }
                    }
                    Ok(BridgeMembers { pages })
                }
            },
            |members, _cx| members,
            cx,
        );
    }

    fn load_more_members(&mut self, cx: &mut Context<Self>) {
        if self.loading_more_members {
            return;
        }
        let key = members_key(&self.space_id, &self.members_query);
        let Some(offset) =
            query_client::data::<BridgeMembers>(&key, cx).and_then(BridgeMembers::next_offset)
        else {
            return;
        };
        self.loading_more_members = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let search = self.members_query.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.space_bridge_members(&space_id, offset, &search).await
        });
        cx.spawn(async move |settings, cx| {
            let result = request.await;
            let _ = settings.update(cx, |settings, cx| {
                if let Ok(page) = result {
                    query_client::update_data::<BridgeMembers>(
                        &key,
                        |members| {
                            if members.next_offset() == Some(offset) {
                                members.pages.push(page);
                            }
                        },
                        cx,
                    );
                }
                settings.loading_more_members = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn check_members_end(&mut self, cx: &mut Context<Self>) {
        let offset = self.members_scroll.offset();
        let max_offset = self.members_scroll.max_offset();
        if f32::from(max_offset.y + offset.y) <= MEMBERS_LOAD_MORE_DISTANCE {
            self.load_more_members(cx);
        }
    }

    fn debounce_members_search(&mut self, cx: &mut Context<Self>) {
        self.members_search_task = Some(cx.spawn(async move |settings, cx| {
            cx.background_executor()
                .timer(MEMBERS_SEARCH_DEBOUNCE)
                .await;
            let _ = settings.update(cx, |settings, cx| {
                settings.members_query = settings.members_search.read(cx).text().trim().to_owned();
                cx.notify();
            });
        }));
    }

    pub(super) fn bridges<'app>(&self, cx: &'app App) -> &'app [SpaceBridgeDetail] {
        query_client::data::<Vec<SpaceBridgeDetail>>(&list_key(&self.space_id), cx)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(super) fn detail_for(&self, selected_id: &str, cx: &App) -> Option<SpaceBridgeDetail> {
        query_client::data::<SpaceBridgeDetail>(&detail_key(&self.space_id), cx)
            .filter(|detail| detail.bridge.id == selected_id)
            .cloned()
    }

    fn link(&self, cx: &App) -> Option<MinecraftLink> {
        query_client::data::<Option<MinecraftLink>>(&link_key(), cx)
            .cloned()
            .flatten()
    }

    fn sync_selection(&mut self, cx: &mut Context<Self>) {
        let bridges = self.bridges(cx).to_vec();
        if bridges.is_empty() {
            if self.selected_bridge_id.is_some() {
                self.selected_bridge_id = None;
            }
        } else if self
            .selected_bridge_id
            .as_ref()
            .is_none_or(|selected| !bridges.iter().any(|bridge| &bridge.bridge.id == selected))
        {
            self.selected_bridge_id = Some(bridges[0].bridge.id.clone());
        }
        let has_selected = select_bridge(&bridges, self.selected_bridge_id.as_deref()).is_some()
            && self.selected_bridge_id.is_some();
        if !has_selected {
            self.bind_server_id.clear();
            self.fresh_config = None;
        }
        let detail = self
            .selected_bridge_id
            .clone()
            .and_then(|selected| self.detail_for(&selected, cx));
        let detail_id = detail.as_ref().map(|detail| detail.bridge.id.clone());
        if detail_id != self.last_detail_id {
            self.last_detail_id = detail_id;
            if let Some(server_id) = detail
                .as_ref()
                .and_then(|detail| detail.servers.first())
                .map(|server| server.server_id.clone())
                .filter(|server_id| !server_id.is_empty())
            {
                self.bind_server_id = server_id;
            }
        }
    }

    pub(super) fn select_tab(&mut self, tab: BridgeSettingsTab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.link_poll = (tab == BridgeSettingsTab::Link).then(|| {
            let space_id = self.space_id.clone();
            cx.spawn(async move |settings, cx| {
                loop {
                    cx.background_executor().timer(LINK_LIST_REFETCH).await;
                    let polled = settings.update(cx, |_settings, cx| {
                        if !crate::main_process::windows::is_main_window_hidden(cx) {
                            query_client::invalidate(&["space", &space_id, "bridge", "list"], cx)
                        }
                    });
                    if polled.is_err() {
                        break;
                    }
                }
            })
        });
        cx.notify();
    }

    pub(super) fn open_moderation(
        &mut self,
        bridge_id: String,
        action: mutualzz_client::bridges::PlayerModerationAction,
        minecraft_uuid: String,
        minecraft_name: String,
        cx: &mut Context<Self>,
    ) {
        use crate::components::modals::player_moderation_modal::{
            PlayerModerationEvent, PlayerModerationModal, PlayerModerationTarget,
        };
        let rest = self.rest.clone();
        let target = PlayerModerationTarget {
            space_id: self.space_id.clone(),
            bridge_id,
            action,
            minecraft_uuid,
            minecraft_name,
        };
        let modal = cx.new(|cx| PlayerModerationModal::new(rest, target, cx));
        let subscription = cx.subscribe(
            &modal,
            |settings, _modal, event: &PlayerModerationEvent, cx| match event {
                PlayerModerationEvent::Close => {
                    settings.moderation = None;
                    cx.notify();
                }
            },
        );
        self.moderation = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn unban_player(&mut self, minecraft_uuid: String, cx: &mut Context<Self>) {
        self.unbanning = Some(minecraft_uuid.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unban_bridge_player(&space_id, &minecraft_uuid).await },
            |settings, result, cx| {
                settings.unbanning = None;
                match result {
                    Ok(unbanned) => {
                        let detail = settings
                            .selected_bridge_id
                            .clone()
                            .and_then(|selected| settings.detail_for(&selected, cx));
                        let failed: Vec<String> = unbanned
                            .results
                            .iter()
                            .filter(|result| !result.ok)
                            .map(|result| match detail.as_ref() {
                                Some(detail) => detail.server_label(&result.server_id),
                                None => result.server_id.clone(),
                            })
                            .collect();
                        if failed.is_empty() {
                            crate::components::toast::show_success(
                                t("settings:minecraftBridge.unbanDone"),
                                cx,
                            );
                        } else {
                            crate::components::toast::show_warning(
                                mutualzz_i18n::t_args(
                                    "settings:minecraftBridge.unbanPartial",
                                    &[("servers", &failed.join(", "))],
                                ),
                                cx,
                            );
                        }
                        query_client::invalidate(
                            &["space", &settings.space_id, "bridge", "bans"],
                            cx,
                        );
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn select_bridge(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        self.selected_bridge_id = Some(bridge_id);
        cx.notify();
    }

    pub(super) fn copy(&mut self, text: String, kind: CopiedSetting, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(kind);
        self.copied_task = Some(cx.spawn(async move |settings, cx| {
            cx.background_executor().timer(COPIED_RESET).await;
            let _ = settings.update(cx, |settings, cx| {
                settings.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn invalidate_space_bridge(&self, cx: &mut App) {
        query_client::invalidate(&["space", &self.space_id, "bridge"], cx);
    }

    fn run_mutation<Output: Send + 'static>(
        &mut self,
        request: impl std::future::Future<Output = anyhow::Result<Output>> + Send + 'static,
        finish: impl FnOnce(&mut Self, anyhow::Result<Output>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let task = Tokio::spawn_result(cx, request);
        cx.spawn(async move |settings, cx| {
            let result = task.await;
            let _ = settings.update(cx, |settings, cx| {
                finish(settings, result, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn on_bridge_updated(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.invalidate_space_bridge(cx);
        query_client::invalidate(&["me", "bridges"], cx);
    }

    pub(super) fn rename_bridge(&mut self, name: String, cx: &mut Context<Self>) {
        self.renaming = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.rename_space_bridge(&space_id, &name).await },
            |settings, result, cx| {
                settings.renaming = false;
                match result {
                    Ok(()) => settings.on_bridge_updated(cx),
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn toggle_archive(&mut self, status: i64, cx: &mut Context<Self>) {
        self.archiving = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let next_status = if status == 1 { 0 } else { 1 };
        self.run_mutation(
            async move { rest.set_space_bridge_status(&space_id, next_status).await },
            |settings, result, cx| {
                settings.archiving = false;
                match result {
                    Ok(()) => settings.on_bridge_updated(cx),
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn rename_server(
        &mut self,
        bridge_id: String,
        server_id: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        self.saving_server = Some(server_id.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move {
                rest.rename_bridge_server(&space_id, &server_id, &display_name)
                    .await
            },
            move |settings, result, cx| {
                settings.saving_server = None;
                match result {
                    Ok(()) => {
                        settings.error = None;
                        settings.invalidate_space_bridge(cx);
                        query_client::invalidate(&["me", "bridges", &bridge_id], cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn rotate_token(&mut self, cx: &mut Context<Self>) {
        self.rotating = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let server_id = Some(self.bind_server_id.trim().to_owned()).filter(|id| !id.is_empty());
        self.run_mutation(
            async move {
                rest.rotate_bridge_token(&space_id, server_id.as_deref())
                    .await
            },
            |settings, result, cx| {
                settings.rotating = false;
                match result {
                    Ok(rotated) => {
                        settings.error = None;
                        settings.fresh_config = Some(rotated.plugin_config);
                        settings.invalidate_space_bridge(cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn on_bridge_removed(&mut self, bridge_id: &str, cx: &mut Context<Self>) {
        self.error = None;
        self.fresh_config = None;
        self.client_state
            .update(cx, |state, _cx| state.bridge_chat.clear(bridge_id));
        if self.selected_bridge_id.as_deref() == Some(bridge_id) {
            self.selected_bridge_id = None;
            self.bind_server_id.clear();
        }
    }

    fn sync_inputs(
        &mut self,
        detail: Option<&SpaceBridgeDetail>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(detail) = detail else {
            return;
        };
        let source = (detail.bridge.id.clone(), detail.bridge.name.clone());
        if self.rename_source.as_ref() != Some(&source) {
            let name = detail.bridge.name.clone();
            self.rename_input
                .update(cx, |input, cx| input.set_content(name, window, cx));
            self.rename_source = Some(source);
        }
        for server in &detail.servers {
            let label = server.label();
            let draft = match self.server_drafts.get(&server.server_id) {
                Some(draft) => draft.clone(),
                None => {
                    let draft = cx.new(|cx| {
                        InputState::new(cx)
                            .with_placeholder(t(
                                "settings:minecraftBridge.serverDisplayNamePlaceholder",
                            ))
                            .with_max_length(mutualzz_client::bridges::BRIDGE_SERVER_NAME_MAX)
                    });
                    self._subscriptions.push(
                        cx.subscribe(&draft, |_settings, _input, _event: &InputStateEvent, cx| {
                            cx.notify()
                        }),
                    );
                    self.server_drafts
                        .insert(server.server_id.clone(), draft.clone());
                    draft
                }
            };
            let source_key = format!("{}:{}", detail.bridge.id, server.server_id);
            if self.server_draft_sources.get(&source_key) != Some(&label) {
                let content = label.clone();
                draft.update(cx, |input, cx| input.set_content(content, window, cx));
                self.server_draft_sources.insert(source_key, label);
            }
        }
    }

    pub(super) fn leave_list_cache(bridge_id: &str, cx: &mut App) {
        query_client::update_data::<Vec<BridgeSummary>>(
            &crate::stores::bridge_queries::bridges_key(),
            |bridges| bridges.retain(|bridge| bridge.id != bridge_id),
            cx,
        );
        query_client::remove(&["me", "bridges", bridge_id], cx);
        query_client::invalidate(&["me", "bridges"], cx);
    }

    fn checklist(
        &self,
        selected: Option<&SpaceBridgeDetail>,
        detail: Option<&SpaceBridgeDetail>,
        has_bridge: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_owner = detail.or(selected).is_none_or(|bridge| !bridge.is_member());
        let has_plugin_config = is_owner
            && (self.fresh_config.is_some()
                || detail.is_some_and(|detail| !detail.tokens.is_empty()));
        let has_discord =
            is_owner && detail.is_some_and(|detail| !detail.discord_bindings.is_empty());
        let has_voice = is_owner && detail.is_some_and(|detail| !detail.voice_bindings.is_empty());
        let has_link = self.link(cx).is_some();
        let item = |id: &'static str,
                    done: bool,
                    key: &str,
                    tab: BridgeSettingsTab,
                    cx: &mut Context<Self>| {
            checklist_item(
                id,
                done,
                t(key),
                cx.listener(move |settings, _event, _window, cx| settings.select_tab(tab, cx)),
                cx,
            )
        };
        paper(
            PaperProps {
                variant: PaperVariant::Outlined,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(1.25))
        .py(theme_spacing(2.0))
        .px(theme_spacing(3.0))
        .mb(theme_spacing(2.0))
        .rounded(px(CHECKLIST_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(t("settings:minecraftBridge.checklist.title")),
        )
        .child(item(
            "bridge-check-bridge",
            has_bridge,
            "settings:minecraftBridge.checklist.bridge",
            BridgeSettingsTab::Bridges,
            cx,
        ))
        .child(item(
            "bridge-check-plugin",
            has_plugin_config,
            "settings:minecraftBridge.checklist.plugin",
            BridgeSettingsTab::Bridges,
            cx,
        ))
        .child(item(
            "bridge-check-discord",
            has_discord,
            "settings:minecraftBridge.checklist.discord",
            BridgeSettingsTab::Discord,
            cx,
        ))
        .child(item(
            "bridge-check-voice",
            has_voice,
            "settings:minecraftBridge.checklist.voice",
            BridgeSettingsTab::Voice,
            cx,
        ))
        .child(item(
            "bridge-check-link",
            has_link,
            "settings:minecraftBridge.checklist.link",
            BridgeSettingsTab::Link,
            cx,
        ))
        .into_any_element()
    }
}

impl Render for MinecraftBridgeSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_queries(cx);
        self.sync_selection(cx);
        let bridges = self.bridges(cx).to_vec();
        let selected = select_bridge(&bridges, self.selected_bridge_id.as_deref())
            .filter(|_bridge| self.selected_bridge_id.is_some())
            .cloned();
        let detail = selected
            .as_ref()
            .and_then(|selected| self.detail_for(&selected.bridge.id, cx));
        self.sync_inputs(detail.as_ref(), window, cx);
        if self.bind_input_source.as_deref() != Some(self.bind_server_id.as_str()) {
            let value = self.bind_server_id.clone();
            self.bind_server_input
                .update(cx, |input, cx| input.set_content(value.clone(), window, cx));
            self.bind_input_source = Some(value);
        }
        self.sync_discord_form(detail.as_ref(), window, cx);
        self.sync_voice_form(detail.as_ref(), window, cx);
        let text_colors = cx.theme().typography.colors;
        let danger = cx.theme().colors.danger;
        let checklist = self.checklist(selected.as_ref(), detail.as_ref(), !bridges.is_empty(), cx);
        let tabs: Vec<AnyElement> = BridgeSettingsTab::ALL
            .iter()
            .map(|tab| {
                let tab = *tab;
                settings_tab(
                    SharedString::from(format!("bridge-tab-{}", tab.key())),
                    t(&format!("settings:minecraftBridge.tabs.{}", tab.key())),
                    self.tab == tab,
                    cx.listener(move |settings, _event, _window, cx| settings.select_tab(tab, cx)),
                    cx,
                )
            })
            .collect();
        let body = match self.tab {
            BridgeSettingsTab::Bridges => {
                self.bridges_tab(&bridges, selected.as_ref(), detail.as_ref(), window, cx)
            }
            BridgeSettingsTab::Discord => match detail.as_ref() {
                Some(detail) if !detail.is_member() => self.discord_tab(detail, window, cx),
                _ => self.tab_gate(detail.is_some(), detail.as_ref(), cx),
            },
            BridgeSettingsTab::Voice => match detail.as_ref() {
                Some(detail) if !detail.is_member() => self.voice_tab(detail, window, cx),
                _ => self.tab_gate(detail.is_some(), detail.as_ref(), cx),
            },
            BridgeSettingsTab::Link => self.link_tab(&bridges, window, cx),
        };
        let modal = self.modal_element(window, cx);

        div()
            .id("minecraft-bridge-settings")
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .child(
                div()
                    .mb(theme_spacing(2.0))
                    .typography(TypographyLevel::BodyMd)
                    .text_color(text_colors.muted)
                    .child(t("settings:minecraftBridge.intro")),
            )
            .child(checklist)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(5.0))
                    .mb(theme_spacing(2.0))
                    .children(tabs),
            )
            .when_some(self.error.clone(), |page, error| {
                page.child(
                    div()
                        .mb(theme_spacing(2.0))
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .child(body)
            .children(modal)
            .children(
                self.moderation
                    .as_ref()
                    .map(|(modal, _subscription)| modal.clone()),
            )
    }
}
