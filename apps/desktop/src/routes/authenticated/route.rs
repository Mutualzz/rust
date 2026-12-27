mod changelog;
mod channel_drag;
mod channel_follows;
mod channel_menu;
mod channels_roles;
mod cosmetic_creator;
mod explore;
mod feed;
mod game_overlay;
mod inbox;
mod lockdown;
mod me_bridges;
mod member_sweep;
mod message_search;
mod navigation;
mod notifications;
mod onboarding;
mod pins;
mod presence;
mod profile_editor;
mod profile_popout;
mod relationships;
mod removed_selection;
mod settings;
mod shortcuts;
mod soundboard;
mod space_drag;
mod space_events;
mod space_guide;
mod space_menu;
mod space_onboarding;
mod space_settings;
mod staff_panel;
mod status;
mod status_page;
mod support_panel;
mod theme_creator;
mod threads;
mod threads_popover;
mod tour;
mod user_menu;
mod voice;
mod voice_member_drag;

pub use channel_menu::{
    open_channel_create, open_channel_list_menu, open_channel_menu, open_channel_message,
    open_channel_settings,
};
pub use inbox::open_inbox;
pub use message_search::SearchSelect;
pub use pins::{ensure_channel_pins, invalidate_channel_pins};
pub use soundboard::{merge_soundboard_sounds, with_sound_bytes};
pub use space_events::open_space_events;
pub use space_menu::{
    SpaceMenuAnchor, custom_emoji_context, open_context_entries, open_group_dm_add_recipient,
    open_group_dm_menu, open_space_create, open_space_invite, open_space_menu,
    patch_message_preferences, toggle_space_header_menu,
};
pub use space_settings::open_space_settings;
pub use threads::{
    close_thread_panel, join_thread, open_create_thread, open_thread_full_view, open_thread_menu,
    open_thread_panel, thread_action_pending,
};
pub use user_menu::{MenuSpaceMember, UserMenuTarget, open_user_menu};
pub use voice::WatchSource;

use mutualzz_i18n::{t, t_args};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, MouseButton, Pixels, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::games::{
    ProcessInfo, catalog_exe_filter, find_matching_process, is_registered_application_id,
    match_games, playing_activity, resolve_rpc_activity_name,
};
use mutualzz_client::navigation::{
    AppRoute, DMS_SPACE_KEY, ExploreTab, RouteMemory, preferred_channel_for_space,
    preferred_direct_message, resolve_mode_route, resolve_resume_route,
};
use mutualzz_client::presence::{
    MediaSnapshot, MergeInput, PresenceActivity, media_activity, merge_activities,
};
use mutualzz_client::{
    ClientState, ConnectionStatus, FriendRequestError, GatewayCommand, GatewayEvent, MemberListRow,
    MessageEvent, MessageNotification, ModeKey, RestClient, run_gateway,
};
use mutualzz_protocol::{Channel, ChannelType, Relationship, User};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, HorizontalAlign, PaperProps, PaperVariant};
use mutualzz_ui_core::{
    SurfaceRole, UiDensityScale, Variant, WallpaperSurfaceRole, apply_ui_density, theme_spacing,
};

use super::friends::friends_page;
use crate::components::button;
use crate::components::channel::channel_list::ChannelList;
use crate::components::channel::channel_list_item::{ChannelListEntry, ChannelListItemHandlers};
use crate::components::dm_channel::dm_channel_item::{
    DmAvatar, DmChannelEntry, DmClickHandler, DmPreview,
};
use crate::components::dm_channel::dm_channel_list::dm_channel_list;
use crate::components::dm_channel::unread_dm_rail_item::{UnreadDmRailEntry, unread_dm_rail_item};
use crate::components::dm_channel::{DmViewData, GROUP_DM_MAX_RECIPIENTS};
use crate::components::friends::{FriendAction, FriendEntry, FriendsData, RelationshipLookup};
use crate::components::logo;
use crate::components::member_list::MemberListData;
use crate::components::paper::{self, paper};
use crate::components::presence::{request_custom_status_emojis, summarize};
use crate::components::profile::popout::{PopoutProfile, PopoutProps, user_profile_popout};
use crate::components::profile::trigger::PopoverPlacement;
use crate::components::quick_switcher::quick_switcher_button::quick_switcher_button;

use crate::components::space::spaces_sidebar::{SpaceRailItem, SpacesSidebar};
use crate::components::space_settings::space_settings_categories::space_settings_categories;
use crate::components::toast::{OpenChannelFromToast, ToastHost};
use crate::components::user::user_bar::UserBar;
use crate::components::user_settings::SettingsToast;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceAction, AppearanceValues,
};
use crate::components::user_settings::pages::app::app_messages_settings::MessagesAction;
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsAction, NotificationsValues,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    BlockedUser, PrivacyAction, PrivacyValues,
};
use crate::components::user_settings::user_settings_modal::UserSettingsModal;
use crate::components::views::text_channel_view::{MessagePane, OpenChannel};
use crate::routes::invite::InvitePage;
use crate::stores::account_settings_store;
use crate::stores::app_store::{AppStore, ListColumn};
use crate::stores::channel_store::ChannelStore;
use crate::stores::desktop_notification_store::{self, DesktopNotification};
use crate::stores::draft_store::DraftStore;
use crate::stores::game_store::{GameStore, PlayedUpdate};
use crate::stores::navigation_store::NavigationStore;
use crate::stores::recent_emoji_store::RecentEmojiStore;
use crate::stores::sound_store::{self, AppSound};
use crate::stores::space_store::SpaceStore;
use crate::utils::idle::{
    AutoIdle, IDLE_POLL_INTERVAL, IdleState, IdleTransition, system_idle_state,
};

type AppliedThemeKey = (
    Option<String>,
    Option<String>,
    Vec<mutualzz_protocol::ApiTheme>,
    Option<String>,
);
const CHANNEL_LIST_RADIUS: f32 = 12.0;

const PRESENCE_LOOP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);
const SCHEDULE_CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);
const REGISTERED_APPLICATION_TTL: std::time::Duration = std::time::Duration::from_secs(10 * 60);

#[derive(Clone, PartialEq, Eq)]
enum Section {
    DirectMessages,
    SpacesList,
    Space(String),
}

pub type FriendInviteDone = Box<dyn FnOnce(bool, &mut App)>;

pub type ProfilePopoutOpener =
    Rc<dyn Fn(User, Option<String>, gpui::Bounds<Pixels>, PopoverPlacement, &mut Window, &mut App)>;

pub fn profile_popout_opener(chat: gpui::WeakEntity<ChatView>) -> ProfilePopoutOpener {
    Rc::new(move |user, display_name, anchor, placement, window, cx| {
        let _ = chat.update(cx, |chat, cx| {
            chat.open_profile_popout(user, display_name, anchor, placement, window, cx)
        });
    })
}

const POPOUT_OFFSET: f32 = 10.0;
const POPOUT_PRIORITY: usize = 4;
const POPOUT_TICK: std::time::Duration = std::time::Duration::from_secs(1);
const POPOUT_REOPEN_GUARD: std::time::Duration = std::time::Duration::from_millis(200);

#[derive(Clone, Copy, PartialEq, Eq)]
enum PopoutSlot {
    Overlay,
    Inline,
}

struct ProfilePopoutState {
    user: User,
    display_name: String,
    anchor: gpui::Bounds<Pixels>,
    placement: PopoverPlacement,
    composer: Option<Entity<crate::components::profile::popout_composer::PopoutComposer>>,
    _composer_subscription: Option<gpui::Subscription>,
    opened_at: std::time::Instant,
    expanded: bool,
    recent_expanded: bool,
    sending: bool,
    space_id: Option<String>,
    show_main: bool,
    view_switch_focus: gpui::FocusHandle,
    roles_expanded: bool,
    role_picker_open: bool,
    role_search: Entity<mutualzz_ui::InputState>,
    role_search_focused: bool,
    role_overrides: HashMap<String, bool>,
    _tick: Task<()>,
}

pub enum ChatEvent {
    LoggedOut,
    SessionExpired,
    GatewayOpened,
}

pub struct ChatView {
    state: Entity<ClientState>,
    user_menu: Entity<crate::components::context_menu::ContextMenu>,
    space_menu: Entity<crate::components::context_menu::ContextMenu>,
    camera_menu: Entity<crate::components::context_menu::ContextMenu>,
    space_invite_modal: Option<
        Entity<crate::components::space::space_invite_to_space_modal::SpaceInviteToSpaceModal>,
    >,
    space_action_confirm: Option<space_menu::SpaceActionState>,
    space_settings: Option<(
        Entity<crate::components::space_settings::SpaceSettingsModal>,
        gpui::Subscription,
    )>,
    space_unban: Option<space_settings::SpaceUnbanState>,
    theme_creator: Option<(
        Entity<crate::components::theme_creator::ThemeCreatorPage>,
        gpui::Subscription,
    )>,
    cosmetic_creator: Option<Entity<crate::components::cosmetic_creator::CosmeticCreatorPage>>,
    group_dm_edit: Option<(
        Entity<crate::components::dm_channel::group_dm_edit::GroupDmEditModal>,
        gpui::Subscription,
    )>,
    group_dm_pending: bool,
    group_dm_add_recipient: Option<(
        Entity<crate::components::dm_channel::group_dm_add_recipient::GroupDmAddRecipientModal>,
        gpui::Subscription,
    )>,
    role_delete: Option<space_settings::RoleDeleteState>,
    space_expression_editor: Option<
        crate::components::settings::expressions::expressions_settings_page::ExpressionEditorTarget,
    >,
    role_add_members: Option<(
        Entity<crate::components::space_settings::role_add_members::SpaceRoleAddMembersModal>,
        gpui::Subscription,
    )>,
    space_invite_create: Option<(
        Entity<crate::components::space::space_invite_modal::SpaceInviteModal>,
        gpui::Subscription,
    )>,
    dm_create: Option<(
        Entity<crate::components::dm_channel::dm_channel_create::DmChannelCreate>,
        gpui::Subscription,
    )>,
    channel_delete: Option<channel_menu::ChannelDeleteState>,
    category_create: Option<String>,
    channel_create: Option<(
        Entity<crate::components::channel::channel_create_modal::ChannelCreateModal>,
        gpui::Subscription,
    )>,
    channel_settings: Option<(
        Entity<crate::components::channel_settings::ChannelSettingsModal>,
        gpui::Subscription,
    )>,
    user_menu_target: Option<user_menu::UserMenuTarget>,
    inbox_open: bool,
    inbox_tab: crate::components::notification_center::inbox_parts::InboxTab,
    inbox_closed_at: Option<std::time::Instant>,
    dm_typing_refresh_at: Option<std::time::Instant>,
    _dm_typing_refresh: Task<()>,
    pub(crate) inbox_trigger_bounds: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    pins_channel_id: Option<String>,
    pins_closed_at: Option<std::time::Instant>,
    quick_switcher: Option<(
        Entity<crate::components::quick_switcher::QuickSwitcher>,
        gpui::Subscription,
    )>,
    shortcuts_help_open: bool,
    guarded_lockdown_space: Option<String>,
    changelog: Option<mutualzz_client::changelogs::UnseenChangelog>,
    changelog_in_flight: bool,
    profile_nudge_pending: bool,
    profile_nudge_open: bool,
    active_tour: Option<tour::ActiveTour>,
    shown_changelog_ids: std::collections::HashSet<String>,
    _keystroke_interceptor: gpui::Subscription,
    pub(crate) pins_trigger_bounds: crate::components::trigger_bounds::TriggerBounds,
    pub(crate) threads_trigger_bounds: crate::components::trigger_bounds::TriggerBounds,
    threads_popover: Option<threads_popover::ThreadsPopoverState>,
    threads_popover_closed_at: Option<std::time::Instant>,
    inbox_new_notification_ids: HashSet<String>,
    inbox_focus: gpui::FocusHandle,
    inbox_revealed: HashSet<String>,
    inbox_image_viewer: Option<mutualzz_protocol::Attachment>,
    inbox_adding_friend_codes: HashSet<String>,
    mention_filters: mutualzz_client::inbox_mentions::MentionFilters,
    mention_filters_open: bool,
    inbox_modal: Option<inbox::InboxModal>,
    mention_filter_anchor: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    member_modal: Option<user_menu::MemberModal>,
    space_moderated: Option<mutualzz_client::voice::SpaceModeration>,
    user_menu_role_overrides: HashMap<String, bool>,
    viewer_can_dm: HashMap<String, bool>,
    user_report_modal: Option<(
        Entity<crate::components::modals::report_content_modal::ReportContentModal>,
        gpui::Subscription,
    )>,
    rest: RestClient,
    connection_status: ConnectionStatus,
    selected_section: Section,
    pub(crate) avatar_method: Option<mutualzz_client::avatar::AvatarEditorMethod>,
    avatar_removing: bool,
    pub(crate) profile_username: Option<String>,
    feed_route: Option<AppRoute>,
    explore_page: Option<explore::ExplorePage>,
    feed_list: Option<(
        crate::components::post::post_list::PostSource,
        Entity<crate::components::post::post_list::PostList>,
    )>,
    profile_viewer: Option<
        Entity<crate::components::profile::viewer::profile_viewer_state::ProfileViewerState>,
    >,
    profile_editor:
        Option<Entity<crate::components::profile::editor::profile_editor_page::ProfileEditorState>>,
    most_recent_by_space: HashMap<String, String>,
    resume_pending: bool,
    route_resumed: bool,
    profile_popout: Option<ProfilePopoutState>,
    account_menu: Option<Entity<crate::components::custom_status::account_menu::AccountMenu>>,
    custom_status_modal: Option<Entity<crate::components::custom_status::modal::CustomStatusModal>>,
    _overlay_subscriptions: Vec<Subscription>,
    popout_closed: Option<(String, std::time::Instant)>,
    media_snapshot: Option<MediaSnapshot>,
    game_activities: Vec<PresenceActivity>,
    rpc_server: Option<crate::main_process::rpc::RpcServer>,
    media_artwork: Option<(String, Vec<u8>)>,
    artwork_url: Option<(String, Option<String>)>,
    pending_artwork: Option<(String, String)>,
    last_presence_hash: Option<String>,
    presence_started: bool,
    _presence_tasks: Vec<Task<()>>,
    member_sweep_task: Option<Task<()>>,
    selected_channel_id: Option<String>,
    channel_covered: bool,
    selected_bridge_id: Option<String>,
    me_bridges_index: bool,
    browse_space_id: Option<String>,
    inline_profile: Option<ProfilePopoutState>,
    guide_rules_modal: Option<(
        Entity<crate::components::space_rules::space_rules_modal::SpaceRulesModal>,
        Subscription,
    )>,
    space_page_scroll: gpui::ScrollHandle,
    channels_roles_tab: channels_roles::ChannelsRolesTab,
    channels_roles_save: channels_roles::ChannelsRolesSave,
    guide_space_id: Option<String>,
    onboarding_flows: HashMap<
        String,
        (
            Entity<crate::components::space_onboarding::space_onboarding_flow::SpaceOnboardingFlow>,
            Subscription,
        ),
    >,
    bridge_pane: Option<Entity<crate::components::views::bridge_chat_view::BridgeChatView>>,
    applied_theme_key: Option<AppliedThemeKey>,
    message_pane: Option<Entity<MessagePane>>,
    open_thread_id: Option<String>,
    thread_pane: Option<Entity<MessagePane>>,
    thread_actions_pending: HashSet<String>,
    thread_create: Option<(
        Entity<crate::components::thread::create_thread_modal::CreateThreadModal>,
        gpui::Subscription,
    )>,
    thread_settings: Option<(
        Entity<crate::components::thread::thread_settings_modal::ThreadSettingsModal>,
        gpui::Subscription,
    )>,
    thread_add_members: Option<(
        Entity<crate::components::thread::thread_add_members_modal::ThreadAddMembersModal>,
        gpui::Subscription,
    )>,
    thread_members: Option<(
        Entity<crate::components::thread::thread_members_modal::ThreadMembersModal>,
        gpui::Subscription,
    )>,
    space_events_modal: Option<(
        Entity<crate::components::space_events::space_events_modal::SpaceEventsModal>,
        gpui::Subscription,
    )>,
    space_event_editor: Option<(
        Entity<crate::components::space_events::space_event_editor_modal::SpaceEventEditorModal>,
        gpui::Subscription,
    )>,
    space_event_cancel: Option<mutualzz_client::space_events::SpaceEvent>,
    pub(crate) voice_chat_open: bool,
    toast_host: Entity<ToastHost>,
    pub(crate) nsfw_confirm: Option<bool>,
    channel_sortable: crate::components::sortable::SortableList,
    channel_drag_released: bool,
    channel_row_bounds: crate::components::voice::member_drag::ChannelRowBounds,
    voice_member_drag: Option<crate::components::voice::member_drag::VoiceMemberDrag>,
    moderating_member: Option<String>,
    space_sortable: crate::components::sortable::SortableList,
    space_drag_released: bool,
    onboarding_active: bool,
    onboarding_preview_flow: Option<(
        u64,
        Entity<crate::components::space_onboarding::space_onboarding_flow::SpaceOnboardingFlow>,
        Subscription,
    )>,
    onboarding_view: Option<(
        Entity<crate::components::onboarding::OnboardingView>,
        Subscription,
    )>,
    staff_panel: Option<Entity<super::staff::StaffPanel>>,
    status_page: Option<Entity<crate::components::status::status_page::StatusPage>>,
    support_panel: Option<Entity<super::support::SupportPanel>>,
    profile_preview: bool,
    profile_preview_requested: bool,
    user_settings_open: bool,
    user_settings_initial_address: &'static str,
    friends_open: bool,
    invite_page: Option<Entity<InvitePage>>,
    pending_join: Option<(String, Option<String>)>,
    _notification_subscription: Subscription,
    _gateway_task: Task<anyhow::Result<()>>,
    gateway_commands: tokio::sync::mpsc::UnboundedSender<GatewayCommand>,
    resolving_channels: std::collections::HashSet<String>,
    voice_runtime: voice::VoiceRuntime,
    _event_task: Task<anyhow::Result<()>>,
    auto_idle: AutoIdle,
    _notification_click_task: Task<()>,
    _idle_task: Task<()>,
}

impl EventEmitter<ChatEvent> for ChatView {}

impl ChatView {
    pub fn current_user(&self, cx: &App) -> Option<mutualzz_protocol::User> {
        self.state.read(cx).current_user.clone()
    }

    pub fn nsfw_enabled(&self, cx: &App) -> bool {
        self.state.read(cx).nsfw_enabled
    }

    pub fn new(
        gateway_url: String,
        token: String,
        rest: RestClient,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let local_settings = crate::stores::account_settings_store::local(cx).clone();
        let state = cx.new(|_cx| {
            let mut state = ClientState::default();
            state.voice.input_mode = local_settings.voice_input_mode;
            state.voice.speaking_threshold = Some(local_settings.speaking_threshold());
            state
        });
        crate::stores::client_state_store::set(state.clone(), cx);
        crate::stores::rest_client_store::set(rest.clone(), cx);
        cx.observe_window_activation(window, |chat, window, cx| {
            if !window.is_window_active() {
                chat.push_to_talk_blur(cx);
            } else if chat.state.read(cx).age_verification_pending {
                chat.check_age_verification(cx);
            }
        })
        .detach();
        cx.defer_in(window, |chat, _window, cx| chat.start_device_watch(cx));
        user_menu::install_user_menu(cx.weak_entity(), cx);
        inbox::install_inbox_opener(cx.weak_entity(), cx);
        space_menu::install_space_menu(cx.weak_entity(), cx);
        let keystroke_interceptor =
            crate::components::global_keyboard_shortcuts::install(cx.weak_entity(), cx);
        crate::main_process::global_shortcuts::install(cx.weak_entity(), cx);
        game_overlay::install_game_overlay(&state, rest.clone(), cx);
        let toast_host = cx.new(|_cx| ToastHost::new(rest.clone()));
        cx.set_global(crate::components::toast::ActiveToastHost(
            toast_host.downgrade(),
        ));
        let notification_subscription = cx.subscribe_in(
            &toast_host,
            window,
            |chat, _host, event: &OpenChannelFromToast, window, cx| {
                chat.open_channel_by_id(&event.channel_id, window, cx);
            },
        );
        let mut notification_clicks = desktop_notification_store::install(cx);
        let notification_click_task = cx.spawn_in(window, async move |chat, cx| {
            while let Some(click) = notification_clicks.recv().await {
                let opened = chat.update_in(cx, |chat, window, cx| {
                    crate::main_process::windows::show_window_with_token(
                        click.activation_token.clone(),
                        window,
                    );
                    if let Some(channel_id) = &click.channel_id {
                        chat.open_channel_by_id(channel_id, window, cx);
                        if let (Some(message_id), Some(pane)) =
                            (click.message_id.clone(), &chat.message_pane)
                        {
                            pane.update(cx, |pane, cx| pane.jump_to_message(message_id, cx));
                        }
                    }
                });
                if opened.is_err() {
                    break;
                }
            }
        });
        crate::stores::bridge_queries::ensure_bridges(&rest, cx);
        let idle_task = cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor().timer(IDLE_POLL_INTERVAL).await;
                if chat.update(cx, |chat, cx| chat.check_idle(cx)).is_err() {
                    break;
                }
            }
        });
        let (event_sender, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();

        let (command_sender, command_receiver) = tokio::sync::mpsc::unbounded_channel();
        crate::stores::lyrics_store::set_commands(command_sender.clone(), cx);
        crate::stores::gateway_requests::set_commands(command_sender.clone(), cx);
        let gateway_task = Tokio::spawn_result(
            cx,
            run_gateway(gateway_url, token, event_sender, command_receiver),
        );

        let event_state = state.clone();
        let initial_settings_applied = std::rc::Rc::new(std::cell::Cell::new(false));
        let event_task = cx.spawn(async move |chat, cx| {
            while let Some(event) = event_receiver.recv().await {
                match event {
                    GatewayEvent::Status(status) => {
                        chat.update(cx, |chat, cx| {
                            chat.connection_status = status;
                            if status == mutualzz_client::ConnectionStatus::Reconnecting {
                                chat.state
                                    .update(cx, |state, _cx| state.voice_gateway_disconnected());
                                chat.drain_voice_effects(cx);
                            }
                            cx.notify();
                        })?;
                    }
                    GatewayEvent::Opened => {
                        chat.update(cx, |_chat, cx| cx.emit(ChatEvent::GatewayOpened))?;
                    }
                    GatewayEvent::AuthenticationFailed => {
                        chat.update(cx, |_chat, cx| cx.emit(ChatEvent::SessionExpired))?;
                    }
                    GatewayEvent::Dispatch {
                        ref name, ref data, ..
                    } => {
                        let is_ready = name == "READY";
                        if name == "LYRICS_RESULT" {
                            let result = data.clone();
                            cx.update(|cx| crate::stores::gateway_requests::resolve(&result, cx));
                            continue;
                        }
                        if name == "DISCORD_IMPORT_PROGRESS" {
                            let result = data.clone();
                            cx.update(|cx| crate::stores::gateway_requests::progress(&result, cx));
                            continue;
                        }
                        if matches!(
                            name.as_str(),
                            "SPACE_MEMBER_PROFILE_ACK"
                                | "DISCORD_IMPORT_ACK"
                                | "MESSAGE_BOOKMARK_ACK"
                                | "MESSAGE_REMINDER_ACK"
                                | "SCHEDULED_MESSAGE_ACK"
                                | "NOTIFICATION_ACK"
                                | "MENTION_ACK"
                                | "STAFF_ACK"
                                | "SPACE_VANITY_ACK"
                                | "ONBOARDING_ACK"
                                | "SPACE_MEMBERS_CHUNK"
                                | "BRIDGE_INVENTORY_EDIT_ACK"
                                | "BRIDGE_SETUP_ACK"
                                | "BRIDGE_SERVER_REMOVE_ACK"
                                | "BRIDGE_SERVER_SETTINGS_ACK"
                        ) {
                            let result = data.clone();
                            cx.update(|cx| crate::stores::gateway_requests::resolve(&result, cx));
                            continue;
                        }
                        if name == "BRIDGE_SERVERS_UPDATE" {
                            if let Some(space_id) =
                                data.get("spaceId").and_then(serde_json::Value::as_str)
                            {
                                let bridge_key = mutualzz_client::query::QueryKey::new([
                                    "space", space_id, "bridge",
                                ]);
                                let flag = |name: &str| {
                                    data.get(name)
                                        .and_then(serde_json::Value::as_bool)
                                        .unwrap_or(false)
                                };
                                let space_id = space_id.to_owned();
                                let bridge_id = data
                                    .get("bridgeId")
                                    .and_then(serde_json::Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned();
                                let (bans, members, inventories, created, deleted) = (
                                    flag("bans"),
                                    flag("members"),
                                    flag("inventories"),
                                    flag("created"),
                                    flag("deleted"),
                                );
                                cx.update(|cx| {
                                    crate::stores::bridge_queries::apply_dispatch(name, data, cx);
                                    crate::stores::query_client::refetch(&bridge_key, cx);
                                    if !bans && !members && !inventories && !deleted {
                                        crate::stores::query_client::refetch(
                                            &crate::stores::bridge_queries::bridge_key(&bridge_id),
                                            cx,
                                        );
                                    }
                                    if bans {
                                        crate::stores::query_client::invalidate(
                                            &["space", &space_id, "bridge", "bans"],
                                            cx,
                                        );
                                    }
                                    if members {
                                        crate::stores::query_client::invalidate(
                                            &["space", &space_id, "bridge", "members"],
                                            cx,
                                        );
                                    }
                                    if inventories && !bridge_id.is_empty() {
                                        crate::stores::query_client::invalidate(
                                            &["bridges", &bridge_id, "inventories"],
                                            cx,
                                        );
                                    }
                                    if created {
                                        crate::stores::query_client::refetch(
                                            &crate::stores::bridge_queries::bridges_key(),
                                            cx,
                                        );
                                    }
                                    if deleted && !bridge_id.is_empty() {
                                        crate::stores::bridge_queries::apply_dispatch(
                                            "BRIDGE_MEMBER_REMOVE",
                                            &serde_json::json!({ "bridgeId": bridge_id }),
                                            cx,
                                        );
                                    }
                                });
                            }
                            if let (Some(bridge_id), Some(paired_server_id)) = (
                                data.get("bridgeId").and_then(serde_json::Value::as_str),
                                data.get("pairedServerId")
                                    .and_then(serde_json::Value::as_str),
                            ) {
                                let bridge_id = bridge_id.to_owned();
                                let paired_server_id = paired_server_id.to_owned();
                                cx.update(|cx| {
                                    crate::stores::bridge_queries::record_pairing(
                                        &bridge_id,
                                        &paired_server_id,
                                        cx,
                                    )
                                });
                            }
                            continue;
                        }
                        if name == "SPACE_MEMBER_UPDATE"
                            && let Ok(member) = serde_json::from_value::<
                                mutualzz_protocol::SpaceMember,
                            >(data.clone())
                        {
                            cx.update(|cx| {
                                crate::stores::profile_store::store_space_member(&member, cx)
                            });
                        }
                        if name == "SPACE_MEMBER_PROFILE_UPDATE" || name == "SPACE_MEMBER_REMOVE" {
                            let field = |key: &str| {
                                data.get(key)
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::to_owned)
                            };
                            if let (Some(space_id), Some(user_id)) =
                                (field("spaceId"), field("userId"))
                            {
                                let removed = name == "SPACE_MEMBER_REMOVE";
                                cx.update(|cx| {
                                    if removed {
                                        crate::stores::profile_store::forget_space_profile(
                                            &space_id, &user_id, cx,
                                        );
                                    } else {
                                        crate::stores::query_client::invalidate(
                                            &["space-profile", &space_id, &user_id],
                                            cx,
                                        );
                                    }
                                });
                            }
                            if name == "SPACE_MEMBER_PROFILE_UPDATE" {
                                continue;
                            }
                        }
                        if name == "USER_PROFILE_UPDATE" {
                            let user_id = data
                                .get("userId")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned);
                            let own_id = event_state.read_with(cx, |state, _cx| {
                                state.current_user.as_ref().map(|user| user.id.clone())
                            });
                            if let Some(user_id) = user_id {
                                cx.update(|cx| {
                                    crate::stores::query_client::invalidate(
                                        &["profile", &user_id],
                                        cx,
                                    );
                                    if own_id.as_deref() == Some(user_id.as_str()) {
                                        crate::stores::query_client::invalidate(
                                            &["own-profile"],
                                            cx,
                                        );
                                    }
                                });
                            }
                            continue;
                        }
                        if name == "MESSAGE_DELETE_BULK"
                            && let Ok(payloads) = serde_json::from_value::<
                                Vec<mutualzz_protocol::MessageDeletePayload>,
                            >(data.clone())
                        {
                            for payload in payloads {
                                chat.update(cx, |chat, cx| {
                                    chat.apply_message_event(MessageEvent::Deleted(payload), cx)
                                })?;
                            }
                        }
                        if crate::stores::post_store::is_post_dispatch(name) {
                            let post_state = event_state.clone();
                            cx.update(|cx| {
                                let account_id = post_state
                                    .read(cx)
                                    .current_user
                                    .as_ref()
                                    .map(|user| user.id.clone());
                                if let Err(error) = crate::stores::post_store::apply_dispatch(
                                    name,
                                    data,
                                    account_id.as_deref(),
                                    cx,
                                ) {
                                    eprintln!("failed to apply {name}: {error:#}");
                                }
                            });
                            continue;
                        }
                        if crate::stores::cosmetic_store::is_cosmetic_dispatch(name) {
                            cx.update(|cx| {
                                if let Err(error) =
                                    crate::stores::cosmetic_store::apply_dispatch(name, data, cx)
                                {
                                    eprintln!("failed to apply {name}: {error:#}");
                                }
                            });
                            continue;
                        }
                        if name == "ACTIVITY_ART_RESULT" {
                            let result = data.clone();
                            chat.update(cx, |chat, cx| {
                                chat.apply_activity_art_result(&result, cx)
                            })?;
                            continue;
                        }
                        if name == "MINECRAFT_LINK_UPDATE" {
                            let link = serde_json::from_value::<
                                Option<mutualzz_client::bridges::MinecraftLink>,
                            >(data.clone())
                            .ok()
                            .flatten();
                            cx.update(|cx| {
                                crate::stores::query_client::set_data(
                                    &mutualzz_client::query::QueryKey::new([
                                        "me", "bridges", "link",
                                    ]),
                                    link,
                                    mutualzz_client::query::QueryOptions::default(),
                                    cx,
                                )
                            });
                        }
                        if name == "THREAD_MEMBERS_UPDATE"
                            && let Some(thread_id) =
                                data.get("threadId").and_then(|value| value.as_str())
                        {
                            let thread_id = thread_id.to_owned();
                            cx.update(|cx| {
                                crate::stores::query_client::invalidate(
                                    &["thread-members", &thread_id],
                                    cx,
                                )
                            });
                        }
                        if name == "FORUM_UPDATE" {
                            cx.update(|cx| {
                                if let Err(error) =
                                    crate::stores::forum_queries::apply_dispatch(name, data, cx)
                                {
                                    eprintln!("failed to apply {name}: {error:#}");
                                }
                            });
                        }
                        if crate::stores::space_event_queries::is_dispatch(name) {
                            let event_state = event_state.clone();
                            cx.update(|cx| {
                                let my_id = event_state
                                    .read(cx)
                                    .current_user
                                    .as_ref()
                                    .map(|user| user.id.clone());
                                if let Err(error) =
                                    crate::stores::space_event_queries::apply_dispatch(
                                        name,
                                        data,
                                        my_id.as_deref(),
                                        cx,
                                    )
                                {
                                    eprintln!("failed to apply {name}: {error:#}");
                                }
                            });
                        }
                        cx.update(|cx| {
                            crate::stores::bridge_queries::refetch_after_dispatch(name, cx)
                        });
                        if mutualzz_client::bridges::is_bridge_dispatch(name) {
                            cx.update(|cx| {
                                crate::stores::bridge_queries::apply_dispatch(name, data, cx)
                            });
                        }
                        let is_message_create = name == "MESSAGE_CREATE";
                        match MessageEvent::parse(name, data) {
                            Ok(Some(message_event)) => {
                                chat.update(cx, |chat, cx| {
                                    chat.apply_message_event(message_event, cx)
                                })?;
                            }
                            Ok(None) => {}
                            Err(error) => eprintln!("failed to parse {name}: {error:#}"),
                        }
                        let (
                            new_notifications,
                            current_user_id,
                            inbox_alerts,
                            space_removals,
                            call_effects,
                            user_fetches,
                        ) = event_state.update(cx, |state, cx| {
                            if let Err(error) = state.apply(event) {
                                eprintln!("failed to apply gateway event: {error:#}");
                            }
                            paper::set_prefer_embossed(state.prefer_embossed);
                            account_settings_store::set_messages(
                                state.message_preferences.clone(),
                                cx,
                            );
                            account_settings_store::set_privacy(
                                state.privacy_preferences.clone(),
                                cx,
                            );
                            mutualzz_ui::set_high_contrast(state.high_contrast);
                            mutualzz_ui::set_reduced_motion(state.reduced_motion);
                            crate::components::cosmetics::cosmetic_motion::set_cosmetic_animation(
                                state.cosmetic_animation,
                            );
                            apply_ui_density(UiDensityScale::from_setting(
                                state.ui_density.as_deref().unwrap_or_default(),
                            ));
                            logo::set_current_icon(
                                state.current_icon.clone(),
                                &state.custom_themes,
                                cx,
                            );
                            if is_ready && !initial_settings_applied.replace(true) {
                                let visible = state.default_member_list_visible;
                                cx.update_global::<AppStore, _>(|store, _cx| {
                                    store.set_member_list_visible(visible);
                                });
                            }
                            cx.notify();
                            let current_user_id =
                                state.current_user.as_ref().map(|user| user.id.clone());
                            (
                                state.take_notifications(),
                                current_user_id,
                                state.take_inbox_alerts(),
                                state.take_space_removals(),
                                state.take_call_effects(),
                                state.take_user_fetches(),
                            )
                        });
                        chat.update(cx, |chat, cx| chat.apply_status_events(cx))?;
                        if is_ready {
                            chat.update(cx, |chat, cx| chat.check_changelog(cx))?;
                        }
                        chat.update(cx, |chat, _cx| {
                            for pane in chat.message_pane.iter().chain(chat.thread_pane.iter()) {
                                pane.update(_cx, |pane, _cx| {
                                    pane.set_current_user_id(current_user_id.clone());
                                });
                            }
                        })?;
                        for alert in inbox_alerts {
                            match alert {
                                mutualzz_client::inbox::InboxAlert::ScheduledFailed(reason) => {
                                    cx.update(|cx| {
                                        crate::components::toast::show_error(
                                            t_args(
                                                "common:notifications.scheduledFailed",
                                                &[("reason", &reason)],
                                            ),
                                            cx,
                                        )
                                    });
                                }
                                mutualzz_client::inbox::InboxAlert::Notification(notification) => {
                                    let toast_message =
                                        match notification.notification_type.as_str() {
                                            "theme_font_removed" => Some(
                                                mutualzz_client::inbox::theme_font_removed_text(
                                                    &notification,
                                                ),
                                            ),
                                            "cosmetic_removed" => {
                                                Some(mutualzz_client::inbox::cosmetic_removed_text(
                                                    &notification,
                                                ))
                                            }
                                            _ => None,
                                        };
                                    if let Some(message) = toast_message {
                                        cx.update(|cx| {
                                            crate::components::toast::show_info(message, cx)
                                        });
                                    }
                                    let desktop = chat.update(cx, |chat, cx| {
                                        chat.inbox_desktop_notification(&notification, cx)
                                    })?;
                                    if let Some(desktop) = desktop {
                                        cx.update(|cx| {
                                            desktop_notification_store::show(
                                                desktop,
                                                cx.active_window().is_some(),
                                                cx,
                                            )
                                        });
                                    }
                                    chat.update(cx, |chat, cx| {
                                        chat.note_inbox_notification(notification.id, cx)
                                    })?;
                                }
                                mutualzz_client::inbox::InboxAlert::BookmarksChanged => {
                                    cx.update(|cx| {
                                        crate::stores::query_client::invalidate(
                                            &[inbox::BOOKMARKS_QUERY],
                                            cx,
                                        )
                                    });
                                    chat.update(cx, |chat, cx| chat.ensure_inbox_query(cx))?;
                                }
                                mutualzz_client::inbox::InboxAlert::RemindersChanged => {
                                    cx.update(|cx| {
                                        crate::stores::query_client::invalidate(
                                            &[inbox::REMINDERS_QUERY],
                                            cx,
                                        )
                                    });
                                    chat.update(cx, |chat, cx| chat.ensure_inbox_query(cx))?;
                                }
                                mutualzz_client::inbox::InboxAlert::ReminderDue => {}
                            }
                        }
                        if !call_effects.is_empty() {
                            chat.update(cx, |chat, cx| chat.apply_call_effects(call_effects, cx))?;
                        }
                        chat.update(cx, |chat, cx| chat.drain_voice_effects(cx))?;
                        if !user_fetches.is_empty() {
                            chat.update(cx, |chat, cx| chat.fetch_missing_users(user_fetches, cx))?;
                        }
                        for removal in space_removals {
                            cx.update(|cx| removed_selection::show_space_removal(removal, cx));
                        }
                        if !new_notifications.is_empty() {
                            chat.update(cx, |chat, cx| {
                                chat.show_notifications(new_notifications, cx)
                            })?;
                        }
                        if is_ready {
                            chat.update(cx, |chat, cx| {
                                if !chat.route_resumed {
                                    chat.resume_pending = true;
                                    cx.notify();
                                }
                                chat.start_presence_loop(cx);
                                chat.start_member_sweep(cx);
                                chat.reload_open_channel(cx)
                            })?;
                        }
                        if is_ready || is_message_create {
                            chat.update(cx, |chat, cx| chat.mark_open_channel_read(cx))?;
                        }
                    }
                }
            }
            Ok(())
        });

        Self {
            state,
            rest,
            connection_status: ConnectionStatus::Connecting,
            selected_section: Section::DirectMessages,
            channel_covered: false,
            avatar_method: None,
            avatar_removing: false,
            profile_username: None,
            profile_viewer: None,
            feed_route: None,
            explore_page: None,
            feed_list: None,
            profile_editor: None,
            most_recent_by_space: HashMap::new(),
            resume_pending: false,
            route_resumed: false,
            profile_popout: None,
            account_menu: None,
            custom_status_modal: None,
            _overlay_subscriptions: Vec::new(),
            popout_closed: None,
            media_snapshot: None,
            game_activities: Vec::new(),
            rpc_server: None,
            media_artwork: None,
            artwork_url: None,
            pending_artwork: None,
            last_presence_hash: None,
            presence_started: false,
            _presence_tasks: Vec::new(),
            member_sweep_task: None,
            selected_channel_id: None,
            selected_bridge_id: None,
            me_bridges_index: false,
            browse_space_id: None,
            inline_profile: None,
            guide_rules_modal: None,
            space_page_scroll: gpui::ScrollHandle::new(),
            channels_roles_tab: channels_roles::ChannelsRolesTab::Customize,
            channels_roles_save: channels_roles::ChannelsRolesSave::default(),
            guide_space_id: None,
            onboarding_flows: HashMap::new(),
            bridge_pane: None,
            applied_theme_key: None,
            message_pane: None,
            open_thread_id: None,
            thread_pane: None,
            thread_actions_pending: HashSet::new(),
            thread_create: None,
            thread_settings: None,
            thread_add_members: None,
            thread_members: None,
            space_events_modal: None,
            space_event_editor: None,
            space_event_cancel: None,
            voice_chat_open: false,
            toast_host,
            nsfw_confirm: None,
            user_menu: crate::components::context_menu::ContextMenu::entity(cx),
            space_menu: crate::components::context_menu::ContextMenu::entity(cx),
            camera_menu: crate::components::context_menu::ContextMenu::entity(cx),
            space_invite_modal: None,
            space_action_confirm: None,
            space_settings: None,
            space_unban: None,
            theme_creator: None,
            cosmetic_creator: None,
            group_dm_edit: None,
            group_dm_pending: false,
            group_dm_add_recipient: None,
            role_delete: None,
            space_expression_editor: None,
            role_add_members: None,
            space_invite_create: None,
            dm_create: None,
            channel_delete: None,
            category_create: None,
            channel_create: None,
            channel_settings: None,
            user_report_modal: None,
            user_menu_target: None,
            inbox_open: false,
            inbox_tab: crate::components::notification_center::inbox_parts::InboxTab::default(),
            inbox_closed_at: None,
            dm_typing_refresh_at: None,
            _dm_typing_refresh: Task::ready(()),
            inbox_trigger_bounds: Rc::new(Cell::new(None)),
            pins_channel_id: None,
            pins_closed_at: None,
            quick_switcher: None,
            shortcuts_help_open: false,
            guarded_lockdown_space: None,
            changelog: None,
            changelog_in_flight: false,
            profile_nudge_pending: false,
            profile_nudge_open: false,
            active_tour: None,
            shown_changelog_ids: std::collections::HashSet::new(),
            _keystroke_interceptor: keystroke_interceptor,
            pins_trigger_bounds: crate::components::trigger_bounds::trigger_bounds(),
            threads_trigger_bounds: crate::components::trigger_bounds::trigger_bounds(),
            threads_popover: None,
            threads_popover_closed_at: None,
            inbox_new_notification_ids: HashSet::new(),
            inbox_focus: cx.focus_handle(),
            inbox_revealed: HashSet::new(),
            inbox_image_viewer: None,
            inbox_adding_friend_codes: HashSet::new(),
            mention_filters: crate::stores::persisted::load(
                crate::stores::inbox_store::MENTION_FILTERS_FILE,
            ),
            mention_filters_open: false,
            inbox_modal: None,
            mention_filter_anchor: Rc::new(Cell::new(None)),
            member_modal: None,
            space_moderated: None,
            user_menu_role_overrides: HashMap::new(),
            viewer_can_dm: HashMap::new(),
            channel_sortable: channel_drag::channel_sortable(),
            channel_drag_released: false,
            channel_row_bounds: Rc::default(),
            voice_member_drag: None,
            moderating_member: None,
            space_sortable: space_drag::space_sortable(),
            space_drag_released: false,
            onboarding_active: false,
            onboarding_preview_flow: None,
            onboarding_view: None,
            staff_panel: None,
            status_page: None,
            support_panel: None,
            profile_preview: false,
            profile_preview_requested: false,
            user_settings_open: false,
            user_settings_initial_address: "",
            friends_open: false,
            invite_page: None,
            pending_join: None,
            _notification_subscription: notification_subscription,
            _gateway_task: gateway_task,
            gateway_commands: command_sender,
            resolving_channels: std::collections::HashSet::new(),
            voice_runtime: voice::VoiceRuntime::default(),
            _event_task: event_task,
            auto_idle: AutoIdle::default(),
            _notification_click_task: notification_click_task,
            _idle_task: idle_task,
        }
    }

    pub(crate) fn rest_client(&self) -> RestClient {
        self.rest.clone()
    }

    pub(crate) fn own_banner_url(&self, cx: &App) -> Option<String> {
        let user_id = self.state.read(cx).current_user.as_ref()?.id.clone();
        match crate::stores::profile_store::read(cx).view(&user_id) {
            crate::stores::profile_store::ProfileView::Loaded(profile) => {
                profile.banner.as_deref().map(|hash| {
                    self.rest.profile_banner_url(
                        &user_id,
                        hash,
                        512,
                        !mutualzz_ui::reduced_motion(),
                    )
                })
            }
            _ => None,
        }
    }

    fn log_out(&mut self, cx: &mut Context<Self>) {
        self.leave_voice(cx);
        self.stop_member_sweep();
        cx.update_global::<AppStore, _>(|store, _cx| store.reset_on_logout());
        crate::main_process::global_shortcuts::sync(cx);
        cx.update_global::<NavigationStore, _>(|store, _cx| store.clear());
        cx.update_global::<SpaceStore, _>(|store, _cx| store.clear());
        cx.update_global::<DraftStore, _>(|store, _cx| store.clear());
        let rest = self.rest.clone();
        Tokio::spawn_result(cx, async move { rest.logout().await }).detach();
        cx.emit(ChatEvent::LoggedOut);
    }

    fn channel_list_nav(
        &self,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> crate::components::channel::channel_list::ChannelListNav {
        use crate::components::channel::channel_list::{
            BridgeChannelEntry, ChannelListNav, EventsNavEntry, GuideNavEntry,
        };
        let active_guide =
            crate::stores::space_guide_queries::active_space_guide(&self.rest, space_id, cx);
        let guide_chat = cx.weak_entity();
        let guide_space_id = space_id.to_owned();
        let guide = active_guide.guide.as_ref().map(|guide| GuideNavEntry {
            progress: mutualzz_client::space_guide::space_guide_progress(
                guide,
                self.state.read(cx).guide_rules_todo(space_id),
            ),
            active: self.guide_space_id.as_deref() == Some(space_id),
            on_open: Rc::new(move |window, cx| {
                let route = AppRoute::SpaceGuide(guide_space_id.clone());
                let _ = guide_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
            }),
        });
        crate::stores::space_event_queries::ensure_space_events(&self.rest, space_id, cx);
        let (event_count, event_live) = {
            let events =
                crate::stores::space_event_queries::space_events(space_id, cx).unwrap_or_default();
            let visible =
                mutualzz_client::space_events::visible_events(self.state.read(cx), &events);
            (
                visible.len(),
                visible.iter().any(mutualzz_client::space_events::is_live),
            )
        };
        let events_chat = cx.weak_entity();
        let events_space_id = space_id.to_owned();
        let events = EventsNavEntry {
            count: event_count,
            live: event_live,
            active: self.space_events_open_for(space_id, cx),
            on_open: Rc::new(move |window, cx| {
                let space_id = events_space_id.clone();
                let _ = events_chat.update(cx, |chat, cx| {
                    chat.show_space_events(space_id, None, window, cx)
                });
            }),
        };
        let state = self.state.read(cx);
        let bridges: Vec<BridgeChannelEntry> = crate::stores::bridge_queries::bridges(cx)
            .iter()
            .filter(|bridge| bridge.space_id == space_id)
            .map(|bridge| BridgeChannelEntry {
                id: bridge.id.clone(),
                name: bridge.name.clone().into(),
                hub_connected: bridge.hub_connected,
                online_count: state
                    .bridge_chat
                    .known_online_count(&bridge.id)
                    .unwrap_or(bridge.online_count),
                unread: state
                    .bridge_chat
                    .unread_for(&bridge.id)
                    .map_or(bridge.unread, |unread| unread.unread),
                active: self.selected_bridge_id.as_deref() == Some(bridge.id.as_str()),
                is_member: bridge.role == Some(mutualzz_client::bridges::BridgeRole::Member),
            })
            .collect();
        let browse_chat = cx.weak_entity();
        let browse_space_id = space_id.to_owned();
        let open_chat = cx.weak_entity();
        let open_space_id = space_id.to_owned();
        ChannelListNav {
            loading: active_guide.loading,
            guide,
            events,
            browse_active: self.browse_space_id.as_deref() == Some(space_id),
            customizable: mutualzz_client::space_onboarding::is_customizable(
                crate::stores::query_client::data::<
                    mutualzz_client::space_onboarding::SpaceOnboarding,
                >(
                    &mutualzz_client::space_onboarding::onboarding_query_key(space_id),
                    cx,
                ),
            ),
            on_browse: Rc::new(move |window, cx| {
                let route = AppRoute::SpaceBrowse(browse_space_id.clone());
                let _ = browse_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
            }),
            bridges,
            on_open_bridge: Rc::new(move |bridge_id, window, cx| {
                let route = AppRoute::SpaceBridge {
                    space_id: open_space_id.clone(),
                    bridge_id: bridge_id.to_owned(),
                };
                let _ = open_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
            }),
        }
    }

    fn set_section(&mut self, section: Section) {
        self.selected_section = section;
    }

    pub(crate) fn active_mode(&self) -> ModeKey {
        if self.feed_route.is_some() {
            return ModeKey::Feed;
        }
        match self.selected_section {
            Section::DirectMessages => ModeKey::Dms,
            Section::SpacesList | Section::Space(_) => ModeKey::Spaces,
        }
    }

    pub(crate) fn client_state(&self) -> &Entity<ClientState> {
        &self.state
    }

    pub(crate) fn inbox_count(&self, cx: &App) -> usize {
        let (for_you, unreads) = self.inbox_tab_counts(cx);
        for_you + unreads
    }

    fn subscribe_member_list(&self, cx: &App) {
        if !cx.global::<AppStore>().member_list_visible {
            return;
        }
        let (Section::Space(space_id), Some(channel_id)) =
            (&self.selected_section, &self.selected_channel_id)
        else {
            return;
        };
        let list_channel_id = self
            .state
            .read(cx)
            .channels
            .get(channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.parent_id.clone())
            .unwrap_or_else(|| channel_id.clone());
        let _ = self
            .gateway_commands
            .send(GatewayCommand::SubscribeMemberList {
                space_id: space_id.clone(),
                channel_id: list_channel_id,
                chunks: vec![0],
            });
    }

    pub(crate) fn member_list_data(&self, cx: &App) -> Option<MemberListData> {
        let Section::Space(space_id) = &self.selected_section else {
            return None;
        };
        let state = self.state.read(cx);
        let window = state
            .member_list_windows
            .get(space_id)
            .cloned()
            .unwrap_or_default();
        let statuses = window
            .rows
            .iter()
            .flatten()
            .filter_map(|row| match row {
                MemberListRow::Member(member) => state
                    .presences
                    .get(&member.user_id)
                    .map(|presence| (member.user_id.clone(), presence.status.clone())),
                MemberListRow::Group(_) => None,
            })
            .collect();
        let summaries = window
            .rows
            .iter()
            .flatten()
            .filter_map(|row| match row {
                MemberListRow::Member(member) => {
                    summarize(state.presences.get(&member.user_id), false, &self.rest, cx)
                        .map(|summary| (member.user_id.clone(), summary))
                }
                MemberListRow::Group(_) => None,
            })
            .collect();
        let space = state.spaces.iter().find(|space| &space.id == space_id);
        let owner_id = space.and_then(|space| space.owner_id.clone());
        let viewer_id = state.current_user.as_ref().map(|user| user.id.clone());
        let viewer_can_moderate = mutualzz_client::permissions::has_permission(
            state.own_space_permissions(space_id),
            mutualzz_client::permissions::PERMISSION_MODERATE_MEMBERS,
        );
        let viewer_sees_pending_rules = mutualzz_client::permissions::can_see_pending_rules(
            state.own_space_permissions(space_id),
        );
        let pending_rules = space
            .filter(|_space| viewer_sees_pending_rules)
            .map(|space| {
                window
                    .rows
                    .iter()
                    .flatten()
                    .filter_map(|row| match row {
                        MemberListRow::Member(member) => {
                            let role_ids: Vec<String> = member
                                .roles
                                .iter()
                                .flatten()
                                .map(|member_role| member_role.role_id.clone())
                                .collect();
                            mutualzz_client::permissions::member_has_pending_rules(
                                space,
                                &member.user_id,
                                &role_ids,
                                member.flags,
                            )
                            .then(|| member.user_id.clone())
                        }
                        MemberListRow::Group(_) => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let member_roles = space
            .map(|space| {
                window
                    .rows
                    .iter()
                    .flatten()
                    .filter_map(|row| match row {
                        MemberListRow::Member(member) => {
                            let role_ids = member
                                .roles
                                .iter()
                                .flatten()
                                .map(|member_role| member_role.role_id.as_str());
                            let role_ids = role_ids.collect::<Vec<_>>();
                            Some((
                                member.user_id.clone(),
                                crate::components::member_list::MemberRoles {
                                    highest: mutualzz_client::highest_role(
                                        space,
                                        role_ids.iter().copied(),
                                    )
                                    .cloned(),
                                    icon: mutualzz_client::icon_role(
                                        space,
                                        role_ids.iter().copied(),
                                    )
                                    .cloned(),
                                },
                            ))
                        }
                        MemberListRow::Group(_) => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let selected_channel_id = self.selected_channel_id.clone().unwrap_or_default();
        let channel_id = state
            .channels
            .get(&selected_channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.parent_id.clone())
            .unwrap_or(selected_channel_id);
        let typing = state
            .typing_user_ids(&channel_id, std::time::Instant::now())
            .into_iter()
            .map(|user_id| {
                let row_user = || {
                    window.rows.iter().flatten().find_map(|row| match row {
                        MemberListRow::Member(member) if member.user_id == user_id => {
                            member.user.as_ref()
                        }
                        _ => None,
                    })
                };
                let resolved = crate::utils::typing_emojis::resolve_user_typing_emojis(
                    state,
                    state.users.get(&user_id).or_else(row_user),
                    Some(space_id),
                    cx,
                );
                (user_id, resolved)
            })
            .collect();
        let gateway_commands = self.gateway_commands.clone();
        let subscribe_space_id = space_id.clone();
        let subscribe_channel_id = channel_id.clone();
        Some(MemberListData {
            key: format!("{space_id}:{channel_id}"),
            window,
            owner_id,
            viewer_id,
            viewer_can_moderate,
            statuses,
            member_roles,
            pending_rules,
            summaries,
            typing,
            on_open_profile: None,
            rest: self.rest.clone(),
            subscribe: std::rc::Rc::new(move |chunks, _cx| {
                let _ = gateway_commands.send(GatewayCommand::SubscribeMemberList {
                    space_id: subscribe_space_id.clone(),
                    channel_id: subscribe_channel_id.clone(),
                    chunks,
                });
            }),
        })
    }

    pub(crate) fn dm_view_data(&self, channel_id: &str, cx: &App) -> Option<DmViewData> {
        let state = self.state.read(cx);
        let channel = state.channels.get(channel_id)?;
        if channel.space_id.is_some() {
            return None;
        }
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let all_recipients: Vec<User> = channel.recipients.iter().flatten().cloned().collect();
        let others: Vec<User> = all_recipients
            .iter()
            .filter(|user| Some(&user.id) != current_user_id.as_ref())
            .cloned()
            .collect();
        let is_group = channel.channel_type != ChannelType::Dm;
        let recipient = others.first().cloned();
        let names = others
            .iter()
            .map(|user| user.display_name().to_owned())
            .collect::<Vec<_>>()
            .join(", ");
        let title = if is_group {
            channel.name.clone().unwrap_or_else(|| names.clone())
        } else {
            recipient
                .as_ref()
                .map(|user| user.display_name().to_owned())
                .unwrap_or_else(|| t("chat:deletedUser").to_owned())
        };
        let statuses = all_recipients
            .iter()
            .map(|user| {
                (
                    user.id.clone(),
                    state.presence_status_for_user(&user.id).to_owned(),
                )
            })
            .collect();
        let summaries = all_recipients
            .iter()
            .filter_map(|user| {
                summarize(state.presences.get(&user.id), false, &self.rest, cx)
                    .map(|summary| (user.id.clone(), summary))
            })
            .collect();
        Some(DmViewData {
            is_group,
            title,
            conversation: channel.name.clone().unwrap_or(names),
            recipient,
            is_full: all_recipients.len() >= GROUP_DM_MAX_RECIPIENTS,
            all_recipients,
            icon_url: self.rest.channel_icon_url(channel),
            rounded_icon: channel.has_rounded_icon(),
            owner_id: channel.owner_id.clone(),
            summaries,
            statuses,
            rest: self.rest.clone(),
        })
    }

    pub(crate) fn author_role_color(
        &self,
        channel_id: &str,
        member: Option<&mutualzz_protocol::MessageMember>,
        cx: &App,
    ) -> Option<String> {
        let state = self.state.read(cx);
        let space_id = state.channels.get(channel_id)?.space_id.as_deref()?;
        let space = state.spaces.iter().find(|space| space.id == space_id)?;
        let role_ids = member?
            .roles
            .as_deref()?
            .iter()
            .map(|member_role| member_role.role_id.as_str());
        mutualzz_client::highest_role(space, role_ids)?
            .color
            .clone()
    }

    pub(crate) fn author_roles(
        &self,
        channel_id: &str,
        member: Option<&mutualzz_protocol::MessageMember>,
        cx: &App,
    ) -> (
        Option<mutualzz_protocol::Role>,
        Option<mutualzz_protocol::Role>,
    ) {
        let state = self.state.read(cx);
        let Some(space) = state
            .channels
            .get(channel_id)
            .and_then(|channel| channel.space_id.as_deref())
            .and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id))
        else {
            return (None, None);
        };
        let Some(member_roles) = member.and_then(|member| member.roles.as_deref()) else {
            return (None, None);
        };
        let role_ids = || {
            member_roles
                .iter()
                .map(|member_role| member_role.role_id.as_str())
        };
        (
            mutualzz_client::highest_role(space, role_ids()).cloned(),
            mutualzz_client::icon_role(space, role_ids()).cloned(),
        )
    }

    pub(crate) fn page_title_bar(
        &self,
        chat: Entity<ChatView>,
        cx: &App,
    ) -> Option<crate::components::window_title_bar::PageTitleBar> {
        if self.onboarding_visible() {
            return None;
        }
        if let Some((page, _subscription)) = &self.theme_creator {
            return Some(self.theme_creator_title_bar(page, chat, cx));
        }
        if let Some(page) = &self.cosmetic_creator {
            return Some(self.cosmetic_creator_title_bar(page, chat, cx));
        }
        if let Some(editor) = &self.profile_editor {
            return Some(self.profile_editor_title_bar(editor, chat, cx));
        }
        if let Some(viewer) = &self.profile_viewer {
            let viewer_state = viewer.read(cx);
            let client_state = self.state.read(cx);
            let title = crate::components::profile::viewer::profile_viewer_page::viewer_title(
                viewer_state,
                client_state,
            );
            let is_self = crate::components::profile::viewer::profile_viewer_page::viewer_is_self(
                viewer_state,
                client_state,
            );
            let back_chat = chat.clone();
            let music_player = viewer_state
                .music_player
                .as_ref()
                .map(|(_music, _autoplay, player)| player.clone());
            let preview_state =
                crate::components::profile::viewer::profile_viewer_page::viewer_preview(
                    viewer_state,
                    client_state,
                    self.profile_preview,
                    cx,
                );
            let preview_available = matches!(
                preview_state,
                crate::components::profile::viewer::profile_viewer_page::ViewerPreview::Active(_)
            );
            if !matches!(
                preview_state,
                crate::components::profile::viewer::profile_viewer_page::ViewerPreview::Off
            ) {
                let back_chat = chat.clone();
                let keep_chat = chat.clone();
                return Some(crate::components::window_title_bar::PageTitleBar {
                    center_extra: music_player.filter(|_player| preview_available).map(|player| {
                        Rc::new(move |window: &mut Window, cx: &mut App| {
                            crate::components::profile::shared::profile_music_player::profile_music_title_bar_button(
                                &player, window, cx,
                            )
                        }) as crate::components::window_title_bar::CenterExtra
                    }),
                    title: t("settings:profile.preview").into(),
                    back_label: t("common:back").into(),
                    back_danger: false,
                    on_back: Rc::new(move |window, cx| {
                        back_chat.update(cx, |chat, cx| {
                            chat.navigate(
                                mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                window,
                                cx,
                            )
                        });
                    }),
                    end: if preview_available {
                        vec![
                            Button::new(
                                "profile-preview-keep-editing",
                                t("settings:profile.editor.keepEditing"),
                                ButtonProps {
                                    color: mutualzz_ui_core::Color::Primary.into(),
                                    size: mutualzz_ui_core::SizeValue::Size(mutualzz_ui_core::Size::Sm),
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(move |_event, window, cx| {
                                keep_chat.update(cx, |chat, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                        window,
                                        cx,
                                    )
                                });
                            })
                            .into_any_element(),
                        ]
                    } else {
                        Vec::new()
                    },
                });
            }
            return Some(crate::components::window_title_bar::PageTitleBar {
                center_extra: music_player.map(|player| {
                    Rc::new(move |window: &mut Window, cx: &mut App| {
                        crate::components::profile::shared::profile_music_player::profile_music_title_bar_button(
                            &player, window, cx,
                        )
                    }) as crate::components::window_title_bar::CenterExtra
                }),
                title,
                back_label: t("common:close").into(),
                back_danger: false,
                on_back: Rc::new(move |window, cx| {
                    back_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
                }),
                end: {
                    let switch_line =
                        crate::components::profile::viewer::profile_viewer_page::viewer_switch_line(
                            viewer,
                            client_state,
                            false,
                            &self.rest,
                            cx,
                        );
                    let customize = is_self.then(|| {
                        crate::components::profile::viewer::profile_viewer_page::customize_profile_button(
                            "profile-viewer-customize",
                            {
                                let customize_chat = chat.clone();
                                move |window, cx| {
                                    customize_chat.update(cx, |chat, cx| {
                                        chat.navigate(
                                            mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                            window,
                                            cx,
                                        );
                                    });
                                }
                            },
                        )
                        .into_any_element()
                    });
                    match switch_line {
                        Some(switch_line) => vec![
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(2.5))
                                .child(switch_line)
                                .children(customize)
                                .into_any_element(),
                        ],
                        None => customize.into_iter().collect(),
                    }
                },
            });
        }
        self.avatar_method?;
        let has_avatar = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|user| user.avatar.is_some());
        Some(
            crate::components::avatar::avatar_editor::avatar_editor_page::avatar_editor_title_bar(
                chat,
                self.avatar_removing,
                has_avatar,
            ),
        )
    }

    pub(crate) fn open_avatar_studio(
        &mut self,
        method: mutualzz_client::avatar::AvatarEditorMethod,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.user_settings_open = false;
        self.navigate(AppRoute::Avatar(method), window, cx);
    }

    pub(crate) fn remove_avatar(&mut self, cx: &mut Context<Self>) {
        self.avatar_removing = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_me(serde_json::json!({ "avatar": null })).await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.avatar_removing = false;
                chat.toast_host.update(cx, |host, cx| match result {
                    Ok(()) => host.show_success(t("settings:profile.avatarRemoved").to_owned(), cx),
                    Err(_) => {
                        host.show_error(t("settings:profile.failedRemoveAvatar").to_owned(), cx)
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn channel_roles(&self, channel_id: &str, cx: &App) -> Vec<mutualzz_protocol::Role> {
        self.state.read(cx).roles_for_channel(channel_id).to_vec()
    }

    pub(crate) fn known_user(&self, user_id: &str, cx: &App) -> Option<User> {
        let state = self.state.read(cx);
        state
            .users
            .get(user_id)
            .cloned()
            .or_else(|| state.current_user.clone().filter(|user| user.id == user_id))
            .or_else(|| {
                state
                    .member_list_windows
                    .values()
                    .flat_map(|window| window.rows.iter().flatten())
                    .find_map(|row| match row {
                        MemberListRow::Member(member) if member.user_id == user_id => {
                            member.user.clone()
                        }
                        _ => None,
                    })
            })
    }

    pub(crate) fn relationship_type_with(&self, user_id: &str, cx: &App) -> Option<u8> {
        self.state.read(cx).relationship_type_with(user_id)
    }

    pub(crate) fn typing_in_channel(
        &self,
        channel_id: &str,
        cx: &App,
    ) -> (
        Vec<String>,
        std::collections::HashMap<String, User>,
        Option<std::time::Instant>,
    ) {
        let state = self.state.read(cx);
        let now = std::time::Instant::now();
        let user_ids = state.typing_user_ids(channel_id, now);
        let users = user_ids
            .iter()
            .filter_map(|user_id| state.users.get(user_id))
            .map(|user| (user.id.clone(), user.clone()))
            .collect();
        (user_ids, users, state.next_typing_expiry(channel_id, now))
    }

    fn schedule_dm_typing_refresh(&mut self, cx: &mut Context<Self>) {
        if self.selected_section != Section::DirectMessages {
            return;
        }
        let now = std::time::Instant::now();
        let next_expiry = {
            let state = self.state.read(cx);
            state
                .direct_message_channels()
                .into_iter()
                .filter(|channel| channel.channel_type == ChannelType::Dm)
                .filter_map(|channel| state.next_typing_expiry(&channel.id, now))
                .min()
        };
        let Some(expires_at) = next_expiry else {
            return;
        };
        if self.dm_typing_refresh_at == Some(expires_at) {
            return;
        }
        self.dm_typing_refresh_at = Some(expires_at);
        self._dm_typing_refresh = cx.spawn(async move |chat, cx| {
            let wait = expires_at.saturating_duration_since(std::time::Instant::now());
            cx.background_executor().timer(wait).await;
            let _ = chat.update(cx, |chat, cx| {
                chat.dm_typing_refresh_at = None;
                cx.notify();
            });
        });
    }

    pub(crate) fn member_list_visible(&self, cx: &App) -> bool {
        cx.global::<AppStore>().member_list_visible
    }

    pub(crate) fn toggle_member_list(&mut self, cx: &mut Context<Self>) {
        cx.update_global::<AppStore, _>(|store, _cx| store.toggle_member_list());
        self.subscribe_member_list(cx);
        cx.notify();
    }
}

impl ChatView {
    fn apply_app_theme(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let custom_themes = state.custom_themes.clone();
        let user_theme_id = state.current_theme_id.clone();
        let space_theme_id = match &self.selected_section {
            Section::Space(space_id) if self.onboarding_view.is_none() => {
                state.space_theme_id(space_id).map(str::to_owned)
            }
            _ => None,
        };
        let preview_wallpaper: Option<String> = None;
        let key = (
            user_theme_id,
            space_theme_id,
            custom_themes,
            preview_wallpaper,
        );
        if self.applied_theme_key.as_ref() == Some(&key) {
            return;
        }
        let account_id = state.current_user.as_ref().map(|user| user.id.clone());
        let rest = self.rest.clone();
        logo::refresh_custom_icon(&key.2, cx);
        crate::contexts::app_theme::apply_app_theme(
            key.0.as_deref(),
            key.1.as_deref(),
            &key.2,
            account_id.as_deref(),
            &rest,
            cx,
        );
        if let Some(wallpaper) = &key.3 {
            crate::contexts::app_theme::override_wallpaper(wallpaper.clone().into(), cx);
        }
        self.applied_theme_key = Some(key);
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.guard_space_lockdown(window, cx);
        self.guard_removed_selection(window, cx);
        self.sync_thread_panel(cx);
        self.sync_onboarding(window, cx);
        self.sync_tour(cx);
        self.apply_app_theme(cx);
        crate::main_process::global_shortcuts::sync(cx);
        self.sync_call_sounds(cx);
        crate::components::voice::video_view::flush_dropped_frames(window);
        if !self.user_settings_open {
            self.user_settings_initial_address = "";
            if cx
                .try_global::<crate::components::global_keyboard_shortcuts::KeybindRecorder>()
                .is_some_and(|recorder| recorder.recording.is_some())
            {
                let recorder = cx
                    .default_global::<crate::components::global_keyboard_shortcuts::KeybindRecorder>();
                recorder.recording = None;
                recorder.conflict = None;
            }
        }
        self.schedule_dm_typing_refresh(cx);
        let state = self.state.read(cx);
        if state.current_user.is_some() {
            let total = state.total_mention_count();
            let color = cx.global::<AppStore>().badge_color.clone();
            crate::main_process::badge::set_badge(total, &color, window, cx);
        }
        if self.resume_pending {
            cx.defer_in(window, |chat, window, cx| chat.resume_route(window, cx));
        }
        let presences: Vec<mutualzz_protocol::PresencePayload> =
            self.state.read(cx).presences.values().cloned().collect();
        request_custom_status_emojis(presences.iter().collect(), &self.rest, cx);
        window.on_next_frame(|_window, cx| crate::stores::lyrics_store::flush(cx));
        let profile_popout = self.profile_popout_overlay(window, cx);
        if self.pending_join.is_some() || self.state.read(cx).created_space_pending() {
            cx.defer_in(window, |chat, window, cx| {
                chat.apply_space_navigation(window, cx)
            });
        }
        if let Some(invite_page) = self.invite_page.clone() {
            return div()
                .relative()
                .size_full()
                .child(invite_page)
                .child(self.toast_host.clone())
                .into_any_element();
        }
        let text_colors = cx.theme().typography.colors;
        let state = self.state.read(cx);

        let explore_active = self.explore_active();
        let feed_active = self.feed_route.is_some() || explore_active;
        let on_dms = self.selected_section == Section::DirectMessages;
        let rail_on_dms = on_dms && !feed_active;
        let weak_chat = cx.weak_entity();
        let select_dms_chat = weak_chat.clone();
        let open_dm_chat = weak_chat.clone();
        let open_dm: DmClickHandler = Rc::new(move |channel_id, window, cx| {
            let _ = open_dm_chat.update(cx, |chat, cx| {
                chat.open_channel_by_id(channel_id, window, cx);
            });
        });
        let unread_dms = state
            .rail_direct_message_channels(self.visible_channel_id())
            .into_iter()
            .map(|channel| {
                let recipients = dm_recipients(channel, state);
                let (title, avatar) = dm_title_and_avatar(channel, &recipients, state, &self.rest);
                unread_dm_rail_item(
                    UnreadDmRailEntry {
                        id: channel.id.clone(),
                        title,
                        avatar,
                        mention_count: state.channel_unread(channel).display_mention_count,
                    },
                    &self.rest,
                    open_dm.clone(),
                    cx,
                )
            })
            .collect();
        let select_space_chat = weak_chat.clone();
        let select_explore_chat = weak_chat;
        let server_rail = SpacesSidebar {
            on_dms: rail_on_dms,
            show_unread_dms_pill: !rail_on_dms && state.unread_direct_message_count() > 0,
            unread_dms,
            spaces: state
                .positioned_spaces()
                .into_iter()
                .map(|space| SpaceRailItem {
                    id: space.id.clone(),
                    name: space.name.clone(),
                    icon_url: self.rest.space_icon_url(space),
                    selected: !feed_active && matches!(&self.selected_section, Section::Space(selected) if *selected == space.id),
                    unread: state.space_has_unread(&space.id)
                        || state.bridge_chat.has_unread_for_space(&space.id),
                })
                .collect(),
            on_select_dms: Rc::new(move |window, cx| {
                let _ = select_dms_chat.update(cx, |chat, cx| {
                    chat.navigate_to_mode(ModeKey::Dms, window, cx);
                });
            }),
            on_select_space: Rc::new(move |space_id, window, cx| {
                let space_id = space_id.to_owned();
                let _ = select_space_chat.update(cx, |chat, cx| {
                    chat.navigate(AppRoute::SpaceHome(space_id), window, cx);
                });
            }),
            explore_active,
            on_select_explore: Rc::new(move |window, cx| {
                let _ = select_explore_chat.update(cx, |chat, cx| {
                    chat.navigate(AppRoute::Explore(ExploreTab::All), window, cx);
                });
            }),
            sortable: Some(self.spaces_sidebar_sortable(cx)),
            on_sort_key: Some(self.spaces_sidebar_key_handler(cx)),
        };

        let channel_list = match &self.selected_section {
            _ if explore_active => self.explore_sidebar(cx),
            _ if feed_active => self.feed_sidebar(cx),
            Section::SpacesList => div().flex_1().min_w_0().into_any_element(),
            Section::Space(space_id) => {
                let collapsed = cx.global::<ChannelStore>().collapsed_categories(space_id);
                let selected_space = state.spaces.iter().find(|space| space.id == *space_id);
                let space_name: SharedString = selected_space
                    .map(|space| space.name.clone())
                    .unwrap_or_default()
                    .into();
                let space_flags = selected_space.map_or(0, |space| space.flag_bits());
                let banner_url = selected_space.and_then(|space| {
                    self.rest
                        .space_banner_url_for(&space.id, space.banner.as_deref())
                });
                let banner_color = selected_space
                    .and_then(|space| space.banner_color.as_deref())
                    .and_then(mutualzz_ui_core::parse_color);
                let known_members = if state.voice_states.by_space(Some(space_id)).is_empty() {
                    Vec::new()
                } else {
                    state.known_space_members(space_id)
                };
                let entries = state
                    .channel_list_channels(
                        space_id,
                        &collapsed,
                        self.selected_channel_id.as_deref(),
                    )
                    .into_iter()
                    .map(|channel| ChannelListEntry {
                        voice_members: if channel.channel_type == ChannelType::Voice {
                            self.voice_channel_members(space_id, &channel.id, &known_members, cx)
                        } else {
                            Vec::new()
                        },
                        can_manage: state.has_channel_permission(
                            &channel.id,
                            mutualzz_client::permissions::PERMISSION_MANAGE_CHANNELS,
                        ),
                        can_open_settings: state.has_channel_permission(
                            &channel.id,
                            mutualzz_client::permissions::PERMISSION_MANAGE_CHANNELS,
                        ) || state.has_channel_permission(
                            &channel.id,
                            mutualzz_client::permissions::PERMISSION_MANAGE_ROLES,
                        ),
                        can_invite: state.has_channel_permission(
                            &channel.id,
                            mutualzz_client::permissions::PERMISSION_CREATE_INVITES,
                        ),
                        id: channel.id.clone(),
                        name: channel.name.clone().unwrap_or_default(),
                        channel_type: channel.channel_type,
                        has_parent: channel.parent_id.is_some(),
                        custom_icon: crate::components::channel::channel_icon::channel_custom_icon(
                            channel, state, &self.rest,
                        ),
                        is_unread: state.channel_is_unread(channel),
                        mention_count: state.channel_unread(channel).display_mention_count,
                        notification_muted: state.channel_notification_muted(&channel.id),
                        active: self.selected_channel_id.as_deref() == Some(channel.id.as_str()),
                        is_collapsed: collapsed.contains(&channel.id),
                        nsfw_locked: state.channel_is_nsfw_locked(&channel.id),
                        can_connect: state.has_channel_permission(
                            &channel.id,
                            mutualzz_client::permissions::PERMISSION_CONNECT,
                        ),
                        voice_active: state.voice.current_channel_id() == Some(channel.id.as_str()),
                        threads: if matches!(
                            channel.channel_type,
                            ChannelType::Text | ChannelType::Forum
                        ) {
                            self.channel_thread_entries(&channel.id, cx)
                        } else {
                            Vec::new()
                        },
                    })
                    .collect::<Vec<ChannelListEntry>>();
                let can_move_channels = mutualzz_client::permissions::has_permission(
                    state.own_space_permissions(space_id),
                    mutualzz_client::permissions::PERMISSION_MANAGE_CHANNELS,
                );
                let sortable = can_move_channels.then(|| {
                    let keys: Vec<SharedString> = entries
                        .iter()
                        .map(|entry| SharedString::from(entry.id.clone()))
                        .collect();
                    self.channel_list_sortable(&keys, cx)
                });
                let open_chat = cx.weak_entity();
                let toggle_chat = cx.weak_entity();
                let toggle_space_id = space_id.clone();
                let join_chat = cx.weak_entity();
                let join_space_id = space_id.clone();
                let voice_chat = cx.weak_entity();
                let thread_chat = cx.weak_entity();
                let nav = self.channel_list_nav(space_id, cx);
                let voice_drag = self.channel_list_voice_drag(&entries, cx);
                ChannelList {
                    space_id: space_id.clone(),
                    space_name,
                    banner_url,
                    banner_color,
                    space_flags,
                    menu_open: self.space_menu_open(cx),
                    can_invite: mutualzz_client::permissions::has_permission(
                        self.state.read(cx).own_space_permissions(space_id),
                        mutualzz_client::permissions::PERMISSION_CREATE_INVITES,
                    ),
                    can_manage: !space_settings_categories(
                        self.state.read(cx).own_space_permissions(space_id),
                        self.state.read(cx).owns_space(space_id),
                    )
                    .is_empty(),
                    active_channel_id: self.selected_channel_id.clone(),
                    entries,
                    handlers: ChannelListItemHandlers {
                        on_open_channel: Rc::new(move |channel_id, window, cx| {
                            let _ = open_chat.update(cx, |chat, cx| {
                                chat.open_channel_by_id(channel_id, window, cx);
                            });
                        }),
                        on_toggle_category: Rc::new(move |category_id, _window, cx| {
                            cx.update_global::<ChannelStore, _>(|store, _cx| {
                                store.toggle_category_collapse(&toggle_space_id, category_id);
                            });
                            let _ = toggle_chat.update(cx, |_chat, cx| cx.notify());
                        }),
                        on_join_voice: Rc::new(move |channel_id, _window, cx| {
                            let _ = join_chat.update(cx, |chat, cx| {
                                chat.join_voice(
                                    Some(join_space_id.clone()),
                                    channel_id.to_owned(),
                                    cx,
                                );
                            });
                        }),
                        on_open_voice_chat: Rc::new(move |channel_id, window, cx| {
                            let _ = voice_chat.update(cx, |chat, cx| {
                                chat.open_channel_by_id(channel_id, window, cx);
                                chat.voice_chat_open = true;
                                cx.notify();
                            });
                        }),
                        on_open_thread: Rc::new(move |thread_id, window, cx| {
                            let _ = thread_chat.update(cx, |chat, cx| {
                                chat.open_thread_full_view(thread_id, window, cx);
                            });
                        }),
                    },
                    sortable,
                    voice: Some(crate::components::channel::channel_list::ChannelListVoice {
                        rest: self.rest.clone(),
                        on_open_profile: Some(profile_popout_opener(cx.weak_entity())),
                        drag: Some(voice_drag),
                    }),
                    nav: Some(nav),
                }
                .into_any_element()
            }
            Section::DirectMessages => {
                let entries = state
                    .direct_message_channels()
                    .into_iter()
                    .map(|channel| {
                        let recipients = dm_recipients(channel, state);
                        let is_direct = channel.channel_type == ChannelType::Dm;
                        let recipient = recipients.first().cloned();
                        let (title, avatar) =
                            dm_title_and_avatar(channel, &recipients, state, &self.rest);
                        let self_id = state.current_user.as_ref().map(|user| user.id.as_str());
                        let preview = if self_id.is_some_and(|self_id| {
                            state.calls.is_ringing_for_me(&channel.id, self_id)
                        }) {
                            Some(DmPreview::Text(t("chat:call.incoming")))
                        } else if self_id
                            .is_some_and(|self_id| state.calls.is_outgoing(&channel.id, self_id))
                        {
                            Some(DmPreview::Text(t("chat:call.calling")))
                        } else if state.calls.is_active(&channel.id) {
                            let in_this_call = state.voice.current_channel_id()
                                == Some(channel.id.as_str())
                                && state.voice.status
                                    != mutualzz_client::voice::VoiceConnectionStatus::Idle;
                            Some(DmPreview::Text(if in_this_call {
                                t("chat:call.inCall")
                            } else {
                                t("chat:call.active")
                            }))
                        } else if is_direct {
                            recipient
                                .as_ref()
                                .and_then(|user| state.presences.get(&user.id))
                                .and_then(|presence| {
                                    summarize(Some(presence), false, &self.rest, cx)
                                })
                                .map(DmPreview::Status)
                        } else {
                            Some(DmPreview::Text(format!(
                                "{} {}",
                                recipients.len(),
                                t("chat:groupDm.manage.members")
                            )))
                        };
                        let typing = recipient
                            .as_ref()
                            .filter(|recipient| {
                                is_direct
                                    && state
                                        .typing_user_ids(&channel.id, std::time::Instant::now())
                                        .contains(&recipient.id)
                            })
                            .map(|recipient| {
                                crate::utils::typing_emojis::resolve_user_typing_emojis(
                                    state,
                                    Some(recipient),
                                    None,
                                    cx,
                                )
                            });
                        DmChannelEntry {
                            typing,
                            id: channel.id.clone(),
                            title,
                            avatar,
                            preview,
                            is_unread: state.channel_is_unread(channel),
                            mention_count: state.channel_unread(channel).display_mention_count,
                            notification_muted: state.channel_unread(channel).notification_muted,
                            blocked: is_direct
                                && recipient
                                    .as_ref()
                                    .is_some_and(|recipient| state.i_blocked(&recipient.id)),
                            active: self.selected_channel_id.as_deref()
                                == Some(channel.id.as_str()),
                        }
                    })
                    .collect();
                let open_chat = cx.weak_entity();
                let new_message_chat = cx.weak_entity();
                paper(
                    PaperProps {
                        surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                        ..paper::default_props()
                    },
                    cx,
                )
                .relative()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded_tl(px(CHANNEL_LIST_RADIUS))
                .border_b_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .p(theme_spacing(1.75))
                        .gap(theme_spacing(1.25))
                        .child(quick_switcher_button(
                            cx.listener(|chat, _event, window, cx| {
                                chat.toggle_quick_switcher(window, cx);
                            }),
                            cx,
                        ))
                        .child(
                            Button::new(
                                "friends",
                                t("chat:friends.title"),
                                ButtonProps {
                                    full_width: true,
                                    horizontal_align: HorizontalAlign::Left,
                                    variant: if self.friends_open {
                                        Variant::Soft
                                    } else {
                                        Variant::Plain
                                    },
                                    ..button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Users).weight(Weight::Fill))
                            .on_click(cx.listener(
                                |chat, _event, window, cx| {
                                    chat.navigate(AppRoute::Friends, window, cx);
                                },
                            )),
                        ),
                )
                .child(dm_channel_list(
                    entries,
                    &self.rest,
                    Rc::new(move |channel_id, window, cx| {
                        let _ = open_chat.update(cx, |chat, cx| {
                            chat.open_channel_by_id(channel_id, window, cx);
                        });
                    }),
                    Rc::new(move |window, cx| {
                        let _ =
                            new_message_chat.update(cx, |chat, cx| chat.open_dm_create(window, cx));
                    }),
                    window,
                    cx,
                ))
                .into_any_element()
            }
        };

        let state = self.state.read(cx);
        let user_bar = state.current_user.clone().map(|account| {
            let presence = state.presences.get(&account.id);
            let settings_chat = cx.weak_entity();
            let voice = self.user_bar_voice_controls(state, &account.id, cx);
            UserBar {
                voice,
                status: presence
                    .map(|presence| presence.status.clone())
                    .unwrap_or_else(|| "offline".to_owned()),
                summary: summarize(presence, false, &self.rest, cx),
                account,
                rest: self.rest.clone(),
                on_open_account: Some({
                    let account_chat = cx.weak_entity();
                    Rc::new(move |anchor, _window, cx| {
                        let _ =
                            account_chat.update(cx, |chat, cx| chat.open_account_menu(anchor, cx));
                    })
                }),
                on_open_settings: Rc::new(move |_window, cx| {
                    let _ = settings_chat.update(cx, |chat, cx| {
                        if chat.blocked_by_lockdown(cx) {
                            return;
                        }
                        chat.user_settings_open = true;
                        cx.notify();
                    });
                }),
            }
        });
        let list_column = self.list_column();
        let channel_list_width = cx.global::<AppStore>().list_width(list_column);
        let voice_stage = self.voice_stage_element(window, cx);
        let nsfw_locked = (!feed_active)
            .then(|| self.nsfw_lock_kind(cx))
            .flatten()
            .map(|kind| self.nsfw_locked_element(kind, cx));
        let space_locked_down = !feed_active && self.lockdown_space(cx).is_some();
        let onboarding_flow = if feed_active {
            None
        } else {
            self.space_onboarding_flow(window, cx)
        };
        let onboarding_active = onboarding_flow.is_some();
        if !onboarding_active && !feed_active {
            self.track_guide_channel_view(cx);
        }
        let resize_bar = {
            use crate::components::panel_resize_bar::{
                PanelResizeBarProps, ResizeEdge, panel_resize_bar,
            };
            panel_resize_bar(
                PanelResizeBarProps {
                    id: "channel-list-resize".into(),
                    edge: ResizeEdge::Right,
                    width: channel_list_width,
                    disabled: space_locked_down,
                    measure_parent: false,
                    on_resize: Rc::new(move |width, cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.set_list_width(list_column, width)
                        });
                    }),
                    on_reset: Some(Rc::new(move |cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.reset_list_width(list_column);
                        });
                    })),
                    on_finish: Rc::new(|cx| cx.global::<AppStore>().save()),
                },
                window,
                cx,
            )
        };

        let (channel_list_lockdown, main_lockdown) = if feed_active {
            (None, None)
        } else {
            (
                self.lockdown_overlay(false, cx),
                self.lockdown_overlay(true, cx),
            )
        };
        let left_column = paper(
            PaperProps {
                variant: PaperVariant::Plain,
                elevation: crate::components::paper::embossed(1, 0),
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..PaperProps::default()
            },
            cx,
        )
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .h_full()
        .when(!onboarding_active, |column| {
            column.w(px(channel_list_width))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .child(server_rail)
                .when(!onboarding_active, |row| {
                    row.child(
                        div()
                            .relative()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(channel_list)
                            .child(resize_bar)
                            .children(channel_list_lockdown),
                    )
                }),
        )
        .children(user_bar.filter(|_| !onboarding_active));

        let studio_page = self.avatar_method.and_then(|method| {
            let account = self.state.read(cx).current_user.clone()?;
            let method_chat = cx.weak_entity();
            let avatar_chat = cx.weak_entity();
            Some(
                crate::components::avatar::avatar_editor::avatar_editor_page::avatar_editor_page(
                    crate::components::avatar::avatar_editor::avatar_editor_page::AvatarEditorProps {
                        method,
                        account,
                        status: self.own_status(cx),
                        rest: self.rest.clone(),
                        on_method_change: Rc::new(move |method, window, cx| {
                            let _ = method_chat.update(cx, |chat, cx| {
                                chat.navigate(AppRoute::Avatar(method), window, cx);
                            });
                        }),
                        on_previous_removed: Rc::new(move |avatar, cx| {
                            let _ = avatar_chat.update(cx, |chat, cx| {
                                chat.state.update(cx, |state, cx| {
                                    state.remove_previous_avatar(&avatar);
                                    cx.notify();
                                });
                            });
                        }),
                    },
                    window,
                    cx,
                ),
            )
        });
        let studio_page = self
            .onboarding_page()
            .or(studio_page)
            .or_else(|| self.staff_panel.clone().map(IntoElement::into_any_element))
            .or_else(|| self.status_page.clone().map(IntoElement::into_any_element))
            .or_else(|| {
                self.support_panel
                    .clone()
                    .map(IntoElement::into_any_element)
            })
            .or_else(|| self.profile_editor_page(window, cx))
            .or_else(|| self.theme_creator_page(window, cx))
            .or_else(|| self.cosmetic_creator_page(window, cx));
        let studio_page = studio_page.or_else(|| {
            let viewer = self.profile_viewer.clone()?;
            let back_chat = cx.weak_entity();
            Some(
                crate::components::profile::viewer::profile_viewer_page::profile_viewer_page(
                    crate::components::profile::viewer::profile_viewer_page::ProfileViewerProps {
                        viewer,
                        preview: self.profile_preview,
                        on_back_to_editor: {
                            let editor_chat = cx.weak_entity();
                            Rc::new(move |window, cx| {
                                let _ = editor_chat.update(cx, |chat, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                        window,
                                        cx,
                                    );
                                });
                            })
                        },
                        client_state: self.state.clone(),
                        rest: self.rest.clone(),
                        on_back: Rc::new(move |window, cx| {
                            let _ = back_chat
                                .update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
                        }),
                        on_customize: {
                            let customize_chat = cx.weak_entity();
                            Rc::new(move |window, cx| {
                                let _ = customize_chat.update(cx, |chat, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                        window,
                                        cx,
                                    );
                                });
                            })
                        },
                    },
                    window,
                    cx,
                ),
            )
        });
        let in_studio = studio_page.is_some();
        let feed_content = if in_studio {
            None
        } else {
            self.explore_content(cx).or_else(|| self.feed_content(cx))
        };
        let page_visible = !in_studio
            && feed_content.is_none()
            && !(self.friends_open && self.selected_section == Section::DirectMessages)
            && self.bridge_pane.is_none()
            && !self.me_bridges_index
            && self.browse_space_id.is_none()
            && self.guide_space_id.is_none()
            && !onboarding_active;
        self.sync_call_stage(page_visible, window, cx);
        let call_player = self.call_player_element(window, cx);

        div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .text_color(text_colors.primary)
            .when_some(studio_page, |root, page| root.child(page))
            .when(!in_studio, |root| {
                root.child(left_column).child(
                    div()
                        .relative()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .map(|area| {
                            if let Some(onboarding_flow) = onboarding_flow {
                                area.child(onboarding_flow)
                            } else if let Some(feed_content) = feed_content {
                                area.child(feed_content)
                            } else if self.friends_open
                                && self.selected_section == Section::DirectMessages
                            {
                                let action_chat = cx.weak_entity();
                                let send_chat = cx.weak_entity();
                                area.child(friends_page(
                                    &self.friends_data(cx),
                                    Rc::new(move |action, user_id, window, cx| {
                                        let user_id = user_id.to_owned();
                                        let _ = action_chat.update(cx, |chat, cx| {
                                            chat.handle_friend_action(action, user_id, window, cx);
                                        });
                                    }),
                                    Rc::new(move |identifier, _window, cx| {
                                        let _ = send_chat.update(cx, |chat, cx| {
                                            chat.send_friend_request(identifier, cx);
                                        });
                                    }),
                                    window,
                                    cx,
                                ))
                            } else if let Some(bridge_pane) = self.bridge_pane.clone() {
                                area.child(bridge_pane)
                            } else if self.me_bridges_index {
                                area.child(self.me_bridges_page(cx))
                            } else if let Some(space_id) = self.browse_space_id.clone() {
                                area.child(self.browse_channels_page(&space_id, window, cx))
                            } else if let Some(space_id) = self.guide_space_id.clone() {
                                area.child(self.space_guide_view(&space_id, window, cx))
                            } else if let Some(nsfw_locked) = nsfw_locked {
                                area.child(nsfw_locked)
                            } else if let Some(voice_stage) = voice_stage {
                                area.child(voice_stage)
                            } else if self.message_pane.is_none()
                                && matches!(self.selected_section, Section::Space(_))
                            {
                                area.child(
                                    crate::components::skeletons::page_skeletons::channel_view_skeleton(mutualzz_i18n::t("chat:loadingChannel"), cx),
                                )
                            } else {
                                area.children(self.message_pane.clone())
                            }
                        })
                        .children(main_lockdown),
                )
            })
            .children(call_player)
            .child(self.toast_host.clone())
            .child(self.user_menu.clone())
            .children(self.user_report_element(cx))
            .children(self.member_modal_element(window, cx))
            .children(self.space_moderated_element(cx))
            .children(self.inbox_image_viewer_element(window, cx))
            .children(self.inbox_modal_element(window, cx))
            .children(self.settings_modals_element(cx))
            .child(self.space_menu.clone())
            .child(self.camera_menu.clone())
            .children(self.space_modals_element(window, cx))
            .children(self.space_unban_element(window, cx))
            .children(self.role_modals_element(window, cx))
            .children(self.channel_modals_element(window, cx))
            .children(self.thread_modals_element(cx))
            .children(self.space_event_modals_element(window, cx))
            .children(self.dm_create_element(cx))
            .children(self.pins_popover(window, cx))
            .children(self.threads_popover_element(window, cx))
            .children(self.shortcut_modals_element(window, cx))
            .children(self.changelog_element(window, cx))
            .children(self.profile_nudge_element(window, cx))
            .children(self.tour_element(window, cx))
            .child(crate::components::tour::product_tour::tour_targets_sweep())
            .children(profile_popout)
            .children(self.account_menu.clone())
            .children(self.custom_status_modal.clone())
            .children(crate::components::modals::delete_confirm::delete_confirm_modal(
                window, cx,
            ))
            .when(self.user_settings_open, |layout| {
                let close_chat = cx.weak_entity();
                let log_out_chat = cx.weak_entity();
                let discord_chat = cx.weak_entity();
                layout.child(UserSettingsModal {
                    initial_address: self.user_settings_initial_address,
                    client_state: self.state.clone(),
                    on_run_discord_import: {
                        let import_chat = cx.weak_entity();
                        Rc::new(move |fields, on_progress, cx| {
                            import_chat
                                .update(cx, |chat, cx| {
                                    chat.run_discord_import(fields, on_progress, cx)
                                })
                                .unwrap_or_else(|_| Task::ready(Err(String::new())))
                        })
                    },
                    on_open_imported_space: {
                        let space_chat = cx.weak_entity();
                        Rc::new(move |space_id, window, cx| {
                            let _ = space_chat.update(cx, |chat, cx| {
                                chat.open_imported_space(space_id, window, cx)
                            });
                        })
                    },
                    on_open_space_profile: {
                        let profile_chat = cx.weak_entity();
                        Rc::new(move |space_id, window, cx| {
                            let _ = profile_chat.update(cx, |chat, cx| {
                                chat.user_settings_open = false;
                                chat.navigate(
                                    mutualzz_client::navigation::AppRoute::ProfileEditor(Some(
                                        space_id,
                                    )),
                                    window,
                                    cx,
                                );
                            });
                        })
                    },
                    on_discord_unlinked: Rc::new(move |cx| {
                        let _ = discord_chat.update(cx, |chat, cx| {
                            chat.state.update(cx, |state, cx| {
                                state.set_discord_id(None);
                                cx.notify();
                            });
                        });
                    }),
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close_chat.update(cx, |chat, cx| {
                            chat.user_settings_open = false;
                            cx.notify();
                        });
                    }),
                    on_log_out: Rc::new(move |_window, cx| {
                        let _ = log_out_chat.update(cx, |chat, cx| chat.log_out(cx));
                    }),
                    current_user: self.state.read(cx).current_user.clone(),
                    current_status: self.own_status(cx),
                    on_open_support: {
                        let support_chat = cx.weak_entity();
                        Rc::new(move |window, cx| {
                            let _ = support_chat.update(cx, |chat, cx| {
                                chat.user_settings_open = false;
                                chat.navigate(
                                    mutualzz_client::navigation::AppRoute::Support,
                                    window,
                                    cx,
                                );
                            });
                        })
                    },
                    on_open_cosmetic_creator: {
                        let cosmetic_chat = cx.weak_entity();
                        Rc::new(move |kind, window, cx| {
                            let _ = cosmetic_chat.update(cx, |chat, cx| {
                                chat.open_cosmetic_creator(None, kind, window, cx);
                            });
                        })
                    },
                    on_customize_profile: {
                        let customize_chat = cx.weak_entity();
                        Rc::new(move |window, cx| {
                            let _ = customize_chat.update(cx, |chat, cx| {
                                chat.navigate(
                                    mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                                    window,
                                    cx,
                                );
                            });
                        })
                    },
                    on_run_setup: {
                        let setup_chat = cx.weak_entity();
                        Rc::new(move |window, cx| {
                            let _ = setup_chat
                                .update(cx, |chat, cx| chat.run_onboarding_again(window, cx));
                        })
                    },
                    on_open_avatar_studio: {
                        let studio_chat = cx.weak_entity();
                        Rc::new(move |method, window, cx| {
                            let _ = studio_chat.update(cx, |chat, cx| {
                                chat.open_avatar_studio(method, window, cx);
                            });
                        })
                    },
                    on_previous_avatar_removed: {
                        let avatar_chat = cx.weak_entity();
                        Rc::new(move |avatar, cx| {
                            let _ = avatar_chat.update(cx, |chat, cx| {
                                chat.state.update(cx, |state, cx| {
                                    state.remove_previous_avatar(&avatar);
                                    cx.notify();
                                });
                            });
                        })
                    },
                    rest: self.rest.clone(),
                    appearance: self.appearance_values(cx),
                    on_appearance_action: {
                        let appearance_chat = cx.weak_entity();
                        Rc::new(move |action, window, cx| {
                            let _ = appearance_chat.update(cx, |chat, cx| {
                                chat.handle_appearance_action(action, window, cx);
                            });
                        })
                    },
                    messages: self.state.read(cx).message_preferences.clone(),
                    on_messages_action: {
                        let messages_chat = cx.weak_entity();
                        Rc::new(move |action, cx| {
                            let _ = messages_chat.update(cx, |chat, cx| {
                                chat.handle_messages_action(action, cx);
                            });
                        })
                    },
                    privacy: self.privacy_values(cx),
                    on_toast: {
                        let toast_chat = cx.weak_entity();
                        Rc::new(move |toast, cx| {
                            let _ = toast_chat.update(cx, |chat, cx| {
                                chat.toast_host.update(cx, |host, cx| match toast {
                                    SettingsToast::Success(message) => {
                                        host.show_success(message, cx)
                                    }
                                    SettingsToast::Error(message) => host.show_error(message, cx),
                                });
                            });
                        })
                    },
                    on_privacy_action: {
                        let privacy_chat = cx.weak_entity();
                        Rc::new(move |action, cx| {
                            let _ = privacy_chat.update(cx, |chat, cx| {
                                chat.handle_privacy_action(action, cx);
                            });
                        })
                    },
                    voice_video: self.voice_video_values(cx),
                    on_voice_video_action: {
                        let voice_video_chat = cx.weak_entity();
                        Rc::new(move |action, cx| {
                            let _ = voice_video_chat.update(cx, |chat, cx| {
                                chat.handle_voice_video_action(action, cx);
                            });
                        })
                    },
                    notifications: self.notifications_values(cx),
                    on_notifications_action: {
                        let notifications_chat = cx.weak_entity();
                        Rc::new(move |action, cx| {
                            let _ = notifications_chat.update(cx, |chat, cx| {
                                chat.handle_notifications_action(action, cx);
                            });
                        })
                    },
                })
            })
            .children(self.screen_share_picker_element(window, cx))
            .children(self.incoming_call_elements(window, cx))
            .children(crate::components::font_picker::font_modals::overlay(window, cx))
            .into_any_element()
    }
}

fn dm_recipients(channel: &Channel, state: &ClientState) -> Vec<User> {
    let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
    channel
        .recipients
        .iter()
        .flatten()
        .filter(|user| Some(user.id.as_str()) != current_user_id)
        .cloned()
        .collect()
}

fn dm_title_and_avatar(
    channel: &Channel,
    recipients: &[User],
    state: &ClientState,
    rest: &RestClient,
) -> (String, DmAvatar) {
    if channel.channel_type == ChannelType::Dm {
        let recipient = recipients.first();
        let title = recipient
            .map(|user| user.display_name().to_owned())
            .unwrap_or_else(|| t("chat:deletedUser").to_owned());
        let status = recipient
            .map(|user| state.presence_status_for_user(&user.id).to_owned())
            .unwrap_or_else(|| "offline".to_owned());
        return (
            title,
            DmAvatar::Direct {
                recipient: recipient.cloned().map(Box::new),
                status,
            },
        );
    }
    let title = channel
        .name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| group_dm_title(recipients));
    let avatar = match rest.channel_icon_url(channel) {
        Some(url) => DmAvatar::GroupIcon {
            url,
            rounded: channel.has_rounded_icon(),
        },
        None => DmAvatar::Group {
            recipients: recipients.to_vec(),
        },
    };
    (title, avatar)
}

fn group_dm_title(recipients: &[User]) -> String {
    let names: Vec<&str> = recipients.iter().map(User::display_name).collect();
    match names.len() {
        0 => t("common:notifications.groupDmChannel").to_owned(),
        1 | 2 => names.join(", "),
        count => format!("{},  +{}", names[..2].join(", "), count - 2),
    }
}
