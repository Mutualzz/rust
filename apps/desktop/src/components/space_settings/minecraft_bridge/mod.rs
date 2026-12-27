mod bans_section;
mod bridge_header;
mod discord_binding_modal;
pub mod link_account;
mod members_section;
mod modals;
mod parts;
mod plugin_setup_section;
mod server_card;
mod server_settings_section;
mod servers_section;
mod setup_server_modal;
mod voice_binding_modal;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, ScrollHandle, Subscription, Task, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{
    BridgeDiscordBinding, BridgeVoiceBinding, DEFAULT_VOICE_ROOM, MinecraftLink, PluginConfig,
    SpaceBridgeDetail, sanitize_server_id,
};
use mutualzz_client::permissions::{
    PERMISSION_BAN_MINECRAFT_PLAYERS, PERMISSION_MANAGE_MINECRAFT_BRIDGE, PERMISSION_MANAGE_SPACE,
    has_minecraft_permission, has_permission,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::button;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::settings::state::SettingsState;
use crate::stores::query_client;

use parts::{PressHandler, checklist_item, notice_card};

const COPIED_RESET: Duration = Duration::from_millis(2000);
const BRIDGE_REFETCH: Duration = Duration::from_secs(15);
const MEMBERS_REFETCH: Duration = Duration::from_secs(60);
const MEMBERS_SEARCH_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CopiedSetting {
    Config,
    Template,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BridgeSettingsModal {
    Create,
    Delete {
        bridge_id: String,
        name: String,
    },
    Unlink {
        name: String,
        uuid: String,
    },
    SetupServer {
        bridge_id: String,
    },
    RemoveServer {
        bridge_id: String,
        server_id: String,
        server_name: String,
        own_token: bool,
    },
    DiscordBinding {
        server_id: String,
        server_name: String,
        binding: Option<BridgeDiscordBinding>,
    },
    VoiceBinding {
        server_id: String,
        server_name: String,
        binding: Option<BridgeVoiceBinding>,
    },
}

pub struct MinecraftBridgeSettings {
    space_id: String,
    rest: RestClient,
    client_state: Entity<ClientState>,
    settings: Entity<SettingsState>,
    fresh_config: Option<PluginConfig>,
    had_bridge: bool,
    error: Option<String>,
    modal: Option<BridgeSettingsModal>,
    modal_pending: bool,
    modal_error: Option<String>,
    create_name: Entity<InputState>,
    create_server_id: Entity<InputState>,
    bridge_renaming: bool,
    rename_input: Entity<InputState>,
    renaming: bool,
    archiving: bool,
    server_drafts: HashMap<String, (Entity<InputState>, Subscription)>,
    saving_servers: HashSet<String>,
    settings_pending: HashMap<String, mutualzz_client::bridges::BridgeServerSettingsPatch>,
    command_drafts: HashMap<String, server_settings_section::CommandDrafts>,
    unbinding_discord: HashSet<String>,
    unbinding_voice: HashSet<String>,
    rotating: bool,
    copied: Option<CopiedSetting>,
    copied_task: Option<Task<()>>,
    members_search: Entity<InputState>,
    members_query: String,
    members_search_task: Option<Task<()>>,
    members_scroll: ScrollHandle,
    loading_more_members: bool,
    guild_input: Entity<InputState>,
    channel_input: Entity<InputState>,
    room_input: Entity<InputState>,
    voice_space_id: String,
    voice_channel_id: String,
    link_account: Option<(Entity<link_account::LinkAccountModal>, Subscription)>,
    setup_code: Option<String>,
    setup_redeem_input: Entity<InputState>,
    generating_setup_code: bool,
    redeeming_setup_code: bool,
    paired_server_id: Option<String>,
    pairings_at_setup_open: u64,
    _bridge_poll: Task<()>,
    _members_poll: Task<()>,
    moderation: Option<(
        Entity<crate::components::modals::player_moderation_modal::PlayerModerationModal>,
        Subscription,
    )>,
    unbanning: Option<String>,
    _subscriptions: Vec<Subscription>,
}

pub(super) fn detail_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge"])
}

fn link_key() -> QueryKey {
    QueryKey::new(["me", "bridges", "link"])
}

fn members_key(space_id: &str, search: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge", "members", search])
}

fn poll_while_open(
    interval: Duration,
    cx: &mut Context<MinecraftBridgeSettings>,
    tick: impl Fn(&mut MinecraftBridgeSettings, &mut Context<MinecraftBridgeSettings>) + 'static,
) -> Task<()> {
    cx.spawn(async move |settings, cx| {
        loop {
            cx.background_executor().timer(interval).await;
            let polled = settings.update(cx, |settings, cx| {
                if !crate::main_process::windows::is_main_window_hidden(cx) {
                    tick(settings, cx);
                }
            });
            if polled.is_err() {
                break;
            }
        }
    })
}

impl MinecraftBridgeSettings {
    pub fn new(
        space_id: String,
        rest: RestClient,
        client_state: Entity<ClientState>,
        settings: Entity<SettingsState>,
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
        let guild_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.guildIdPlaceholder"))
        });
        let channel_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.channelIdPlaceholder"))
        });
        let setup_redeem_input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:minecraftBridge.redeemPlaceholder"))
        });
        let room_input = cx.new(|cx| InputState::new(cx).with_placeholder(DEFAULT_VOICE_ROOM));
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
        let sanitize = |_settings: &mut Self,
                        input: &Entity<InputState>,
                        _event: &InputStateEvent,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            let text = input.read(cx).text().to_owned();
            let sanitized = sanitize_server_id(&text);
            if sanitized != text {
                input.update(cx, |input, cx| input.set_content(sanitized, window, cx));
            }
            cx.notify();
        };
        let uppercase = |_settings: &mut Self,
                         input: &Entity<InputState>,
                         _event: &InputStateEvent,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            let text = input.read(cx).text().to_owned();
            let upper = text.to_uppercase();
            if upper != text {
                input.update(cx, |input, cx| input.set_content(upper, window, cx));
            }
            cx.notify();
        };
        let subscriptions = vec![
            cx.subscribe_in(&guild_input, window, strip_spaces),
            cx.subscribe_in(&channel_input, window, strip_spaces),
            cx.subscribe_in(&room_input, window, sanitize),
            cx.subscribe_in(&create_server_id, window, sanitize),
            cx.subscribe_in(&setup_redeem_input, window, uppercase),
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
        let bridge_poll = poll_while_open(BRIDGE_REFETCH, cx, |settings, cx| {
            if settings.link(cx).is_none() {
                query_client::refetch(&detail_key(&settings.space_id), cx);
            }
        });
        let members_poll = poll_while_open(MEMBERS_REFETCH, cx, |settings, cx| {
            query_client::invalidate(&["space", &settings.space_id, "bridge", "members"], cx)
        });
        Self {
            space_id,
            rest,
            client_state,
            settings,
            fresh_config: None,
            had_bridge: false,
            error: None,
            modal: None,
            modal_pending: false,
            modal_error: None,
            create_name,
            create_server_id,
            bridge_renaming: false,
            rename_input,
            renaming: false,
            archiving: false,
            server_drafts: HashMap::new(),
            saving_servers: HashSet::new(),
            settings_pending: HashMap::new(),
            command_drafts: HashMap::new(),
            unbinding_discord: HashSet::new(),
            unbinding_voice: HashSet::new(),
            rotating: false,
            copied: None,
            copied_task: None,
            members_search,
            members_query: String::new(),
            members_search_task: None,
            members_scroll: ScrollHandle::new(),
            loading_more_members: false,
            guild_input,
            channel_input,
            room_input,
            voice_space_id: String::new(),
            voice_channel_id: String::new(),
            link_account: None,
            setup_code: None,
            setup_redeem_input,
            generating_setup_code: false,
            redeeming_setup_code: false,
            paired_server_id: None,
            pairings_at_setup_open: 0,
            _bridge_poll: bridge_poll,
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
            &detail_key(&self.space_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { Ok(rest.space_bridge(&space_id).await.ok()) }
            },
            cx,
        );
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

    fn bridge(&self, cx: &App) -> Option<SpaceBridgeDetail> {
        query_client::data::<Option<SpaceBridgeDetail>>(&detail_key(&self.space_id), cx)
            .cloned()
            .flatten()
    }

    fn link(&self, cx: &App) -> Option<MinecraftLink> {
        query_client::data::<Option<MinecraftLink>>(&link_key(), cx)
            .cloned()
            .flatten()
    }

    fn own_permissions(&self, cx: &App) -> u64 {
        self.client_state
            .read(cx)
            .own_space_permissions(&self.space_id)
    }

    fn show_servers(&self, cx: &mut Context<Self>) {
        self.settings.update(cx, |settings, cx| {
            settings.go_to("minecraft-bridge/servers", cx)
        });
    }

    fn shows_players(&self, cx: &App) -> bool {
        self.settings
            .read(cx)
            .location()
            .and_then(|location| location.subcategory)
            .is_some_and(|subcategory| subcategory.id == "players")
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

    fn reset_after_bridge_delete(&mut self, bridge_id: &str, cx: &mut Context<Self>) {
        self.error = None;
        self.fresh_config = None;
        self.client_state
            .update(cx, |state, _cx| state.bridge_chat.clear(bridge_id));
    }

    fn go_to_servers(&self, cx: &mut Context<Self>) -> PressHandler {
        Box::new(cx.listener(|settings, _event, _window, cx| settings.show_servers(cx)))
    }

    fn checklist(
        &self,
        bridge: &SpaceBridgeDetail,
        has_plugin_config: bool,
        has_link: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_discord = !bridge.discord_bindings.is_empty();
        let has_voice = !bridge.voice_bindings.is_empty();
        settings_card(cx)
            .gap(theme_spacing(1.25))
            .children(card_heading(
                Some(t("settings:minecraftBridge.checklist.title").into()),
                None,
                cx,
            ))
            .child(checklist_item(
                "bridge-check-plugin",
                has_plugin_config,
                t("settings:minecraftBridge.checklist.plugin"),
                Some(self.go_to_servers(cx)),
                cx,
            ))
            .child(checklist_item(
                "bridge-check-discord",
                has_discord,
                t("settings:minecraftBridge.checklist.discord"),
                Some(self.go_to_servers(cx)),
                cx,
            ))
            .child(checklist_item(
                "bridge-check-voice",
                has_voice,
                t("settings:minecraftBridge.checklist.voice"),
                Some(self.go_to_servers(cx)),
                cx,
            ))
            .child(checklist_item(
                "bridge-check-link",
                has_link,
                t("settings:minecraftBridge.checklist.link"),
                None,
                cx,
            ))
            .into_any_element()
    }

    fn get_started(&self, cx: &mut Context<Self>) -> AnyElement {
        if !has_permission(self.own_permissions(cx), PERMISSION_MANAGE_SPACE) {
            return notice_card(
                vec![
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .child(t("settings:minecraftBridge.noBridgesMember"))
                        .into_any_element(),
                ],
                cx,
            );
        }
        notice_card(
            vec![
                div()
                    .typography(TypographyLevel::BodyMd)
                    .child(t("settings:minecraftBridge.getStartedHint"))
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .child(
                        Button::new(
                            "bridge-create-first",
                            t("settings:minecraftBridge.create"),
                            button::default_props(),
                        )
                        .on_click(
                            cx.listener(|settings, _event, _window, cx| settings.open_create(cx)),
                        ),
                    )
                    .into_any_element(),
            ],
            cx,
        )
    }

    fn bridge_body(
        &mut self,
        bridge: &SpaceBridgeDetail,
        link: Option<&MinecraftLink>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let has_plugin_config = self.fresh_config.is_some() || !bridge.tokens.is_empty();
        let setup_incomplete = !has_plugin_config || link.is_none();
        let permissions = self.own_permissions(cx);
        let can_manage = has_minecraft_permission(permissions, PERMISSION_MANAGE_MINECRAFT_BRIDGE);
        let can_ban = has_minecraft_permission(permissions, PERMISSION_BAN_MINECRAFT_PLAYERS);
        let mut children = vec![self.bridge_header(bridge, link, can_manage, window, cx)];
        if can_manage && setup_incomplete {
            children.push(self.checklist(bridge, has_plugin_config, link.is_some(), cx));
        }
        if let Some(config) = self.fresh_config.clone().filter(|_config| can_manage) {
            children.push(self.fresh_config_card(&bridge.bridge.id, &config, cx));
        }
        let tab_body = if self.shows_players(cx) {
            let mut sections = vec![self.members_section(bridge.bridge.id.clone(), can_ban, cx)];
            if can_ban {
                sections.push(self.bans_section(cx));
            }
            sections
        } else if can_manage {
            vec![
                self.servers_section(bridge, window, cx),
                self.plugin_setup_section(bridge, cx),
            ]
        } else {
            Vec::new()
        };
        children.push(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(3.0))
                .children(tab_body)
                .into_any_element(),
        );
        children
    }
}

impl Render for MinecraftBridgeSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_queries(cx);
        let bridge = self.bridge(cx);
        if let Some(bridge) = bridge.as_ref() {
            self.sync_command_drafts(bridge, window, cx);
        }
        let link = self.link(cx);
        if bridge.is_none() && self.had_bridge {
            self.fresh_config = None;
        }
        self.had_bridge = bridge.is_some();
        if link.is_some() {
            self.link_account = None;
        }
        if let Some(BridgeSettingsModal::SetupServer { bridge_id }) = &self.modal
            && crate::stores::bridge_queries::last_pairing(cx).is_some_and(|pairing| {
                &pairing.bridge_id == bridge_id && pairing.count > self.pairings_at_setup_open
            })
        {
            self.modal = None;
        }
        let danger = cx.theme().colors.danger;
        let body = match bridge.as_ref() {
            Some(bridge) => self.bridge_body(bridge, link.as_ref(), window, cx),
            None => vec![self.get_started(cx)],
        };
        let modal = self.modal_element(window, cx);

        div()
            .id("minecraft-bridge-settings")
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .w_full()
            .when_some(self.error.clone(), |page, error| {
                page.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .children(body)
            .children(modal)
            .children(
                self.link_account
                    .as_ref()
                    .map(|(modal, _subscription)| modal.clone()),
            )
            .children(
                self.moderation
                    .as_ref()
                    .map(|(modal, _subscription)| modal.clone()),
            )
    }
}
