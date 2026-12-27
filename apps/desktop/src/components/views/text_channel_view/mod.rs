mod dm_call;
mod forum_composer;
mod forum_view;
pub(crate) mod message;
mod message_input;
pub(crate) mod message_list;
mod send_flight;
mod thread_panel;
mod typing_indicator;
mod voice_chat;

use crate::components::channel::channel_icon::{
    channel_entity_icon, channel_icon_or_glyph, stored_channel_custom_icon,
};
use crate::components::channel::channel_name::channel_name_plain;
use crate::components::context_menu::ContextMenu;
use crate::components::context_menu::message_context_menu::{
    MessageInboxState, MessageMenuTarget, message_context_menu, message_menu_elevation,
};
use crate::components::dm_channel::DmViewData;
use crate::components::dm_channel::dm_channel_header::{dm_avatar, dm_channel_header};
use crate::components::dm_channel::dm_group_member_list::dm_group_member_list;
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::icon_button;
use crate::components::markdown::hover_toolbar::HoverToolbar;
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::markdown::markdown_renderer::{
    MarkdownContext, MarkdownLook, markdown_renderer,
};
use crate::components::member_list::MemberList;
use crate::components::message::blocked_messages_notice::BlockedMessagesNotice;
use crate::components::message::message_attachment::{
    AttachmentHandlers, image_viewer, message_attachment,
};
use crate::components::message::message_embed::{EmbedProps, FavoriteToggle, message_embed};
use crate::components::message::message_quick_reactions::{
    TOOLBAR_BUTTON_SIZE, quick_reaction_button,
};
use crate::components::message::message_reactions::{ReactionToggleHandler, message_reactions};
use crate::components::paper::{self, paper};
use crate::components::post::post_embed_preview::{PostPreviewProps, post_embed_preview};
use crate::components::space::coded_link_preview::{CodedLinkProps, coded_link_preview};
use crate::components::user::user_avatar as avatar;
use crate::components::user_settings::pages::app::app_messages_settings::MessagesAction;
use crate::stores::account_settings_store;
use crate::stores::message_store::{self, ScrollAnchor};
use crate::stores::recent_emoji_store::RecentEmojiStore;
use crate::utils::emojis::{composer_shortcode, unified_for, unified_to_emoji};
use crate::utils::quick_reactions::{
    MENU_QUICK_REACTION_LIMIT, QuickReactionItem, QuickReactionKind, TOOLBAR_QUICK_REACTION_LIMIT,
    quick_reaction_items,
};
use chrono::{DateTime, Local, NaiveDate};
use gpui::{
    AnyElement, App, Context, Entity, Focusable, FollowMode, FontWeight, Hsla, KeyBinding,
    ListAlignment, ListOffset, ListScrollEvent, ListState, MouseButton, MouseDownEvent,
    MouseUpEvent, SharedString, Task, WeakEntity, Window, actions, anchored, deferred, div,
    linear_color_stop, linear_gradient, list, prelude::*, px, transparent_black,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use message::*;
use message_input::*;
use message_list::*;
use mutualzz_client::markdown::{
    MarkdownBlock, MarkdownInline, MarkdownRole, MentionKind, emoticon_conversion,
    is_emoji_only_message, parse_markdown_with_role,
};
use mutualzz_client::permissions::{
    PERMISSION_ADD_REACTIONS, PERMISSION_MANAGE_MESSAGES, PERMISSION_PIN_MESSAGES, has_permission,
};
use mutualzz_client::{
    ChannelMessages, MAX_MESSAGE_LENGTH, MessageChange, MessageEvent, PendingAttachment,
    QueuedMessageStatus, RestClient, UploadProgress, generate_snowflake,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::{
    Attachment, MESSAGE_TYPE_CALL_ENDED, MESSAGE_TYPE_CALL_MISSED, MESSAGE_TYPE_CHANNEL_PINNED,
    MESSAGE_TYPE_DEFAULT, MESSAGE_TYPE_REPLY, MESSAGE_TYPE_SYSTEM, Message, ReactionEmoji, User,
};
use mutualzz_ui::FocusOnMouseDown;
use mutualzz_ui::{
    ActiveTheme, ButtonColor, DividerColor, DividerOrientation, DividerProps, DividerText,
    IconButton, IconButtonProps, InputState, InputStateEvent, PaperProps, StyledTypography,
    Tooltip, TooltipPlacement, TooltipProps, divider, divider_with_text, icon_slot,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Shape, ShapeValue, Size, SizeValue, SurfaceRole, TypographyColor,
    TypographyLevel, theme_spacing, with_alpha,
};
use send_flight::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

actions!(
    message_pane,
    [AttachFiles, SendMessage, SaveEdit, CancelEdit, CancelReply]
);

const COMPOSER_PICKER_LEFT_OFFSET: f32 = 350.0;
const THREAD_PANEL_MAX_WIDTH_FRACTION: f32 = 0.6;
const JUMP_MAX_HISTORY_PAGES: usize = 20;
const TYPING_SEND_COOLDOWN: Duration = Duration::from_secs(8);
pub(crate) const QUICK_DIVIDER_OPACITY: f32 = 0.5;
const JUMP_HIGHLIGHT_DURATION: Duration = Duration::from_secs(2);
const JUMP_HIGHLIGHT_ALPHA: u8 = 50;
const EASE_OUT_X1: f32 = 0.0;
const EASE_OUT_Y1: f32 = 0.0;
const EASE_OUT_X2: f32 = 0.58;
const EASE_OUT_Y2: f32 = 1.0;
const PICKER_SIZE: f32 = 500.0;
const PICKER_MARGIN: f32 = 8.0;
const PICKER_ANCHOR_OFFSET: f32 = 28.0;
const PLUS_MENU_OFFSET: f32 = 8.0;
const PICKER_REOPEN_GUARD: std::time::Duration = std::time::Duration::from_millis(250);
const EMOJI_PICKER_PRIORITY: usize = 3;
const DM_END_AVATAR_SIZE: f32 = 64.0;
const DM_END_GROUP_AVATAR_SIZE: f32 = 96.0;
const SYSTEM_ICON_SIZE: f32 = 20.0;
const DEFAULT_PADDING_Y: f32 = 3.2;
const DEFAULT_HEADER_MARGIN_TOP: f32 = 10.0;
const COMPACT_PADDING_Y: f32 = 1.0;
const COMPACT_HEADER_MARGIN_TOP: f32 = 2.0;
const COMPACT_DENSITY_GROUP_GAP: f32 = 4.0;
const DEFAULT_DENSITY_GROUP_GAP: f32 = 6.0;
const SPACIOUS_DENSITY_GROUP_GAP: f32 = 14.0;
const COMPACT_AUTHOR_PADDING_BOTTOM: f32 = 0.25;
const MESSAGE_INFO_PADDING_TOP: f32 = 2.0;
const SENDING_OPACITY: f32 = 0.5;
const EDIT_KEY_CONTEXT: &str = "MessageEdit";
const REPLY_MARGIN_BOTTOM: f32 = 0.5;
const REPLY_CONNECTOR_AREA_WIDTH: f32 = 62.0;
const REPLY_CONNECTOR_PADDING_RIGHT: f32 = 4.0;
const REPLY_CONNECTOR_WIDTH: f32 = 26.0;
const REPLY_CONNECTOR_HEIGHT: f32 = 14.0;
const REPLY_CONNECTOR_BORDER: f32 = 2.0;
const REPLY_CONNECTOR_RADIUS: f32 = 6.0;
const REPLY_CONNECTOR_OPACITY: f32 = 0.35;
const REPLY_CONTENT_GAP: f32 = 1.5;
const REPLY_AVATAR_SIZE: f32 = 28.0;
const EDITED_TOOLTIP_OFFSET: f32 = 8.0;
const HEADER_DIVIDER_ALPHA: u8 = 22;
const HEADER_MAX_HEIGHT: f32 = 47.2;
const HEADER_ICON_SIZE: f32 = 16.0;
const TOPIC_DIVIDER_MARGIN: f32 = 2.0;
const GROUP_WINDOW_SECONDS: i64 = 10 * 60;
pub(crate) const TOOLBAR_ELEVATION: i8 = 2;
pub(crate) const TOOLBAR_ELEVATION_EMBOSSED: i8 = 5;
pub(crate) const TOOLBAR_RADIUS: f32 = 10.0;
pub(crate) const TOOLBAR_INSET_RIGHT: f32 = 20.0;
pub(crate) const HEADER_TOOLBAR_TOP: f32 = -36.0;
pub(crate) const COMPACT_TOOLBAR_TOP: f32 = -16.0;
const TOOLBAR_TOOLTIP_OFFSET: f32 = 16.0;
const COMPOSER_ELEVATION: i8 = 1;
pub(crate) const WALLPAPER_CONTENT_PADDING_LEFT: f32 = 3.0;
pub(crate) const WALLPAPER_CONTENT_PADDING_RIGHT: f32 = 3.5;
pub(crate) const WALLPAPER_CONTENT_PADDING_BOTTOM: f32 = 3.5;

pub(crate) fn composer_surface(role: mutualzz_ui_core::WallpaperSurfaceRole) -> PaperProps {
    if mutualzz_ui::has_wallpaper() {
        PaperProps {
            elevation: 0,
            surface_role: Some(SurfaceRole::Wallpaper(role)),
            ..paper::default_props()
        }
    } else {
        PaperProps {
            elevation: crate::components::paper::embossed(
                COMPOSER_ELEVATION_EMBOSSED,
                COMPOSER_ELEVATION,
            ),
            ..paper::default_props()
        }
    }
}
const COMPOSER_ELEVATION_EMBOSSED: i8 = 5;
const SLOWMODE_ICON_SIZE: f32 = 16.0;
const COMPOSER_RADIUS: f32 = 6.0;
const EDITOR_PADDING: f32 = 4.0;
const DENIED_COMPOSER_OPACITY: f32 = 0.5;
const MESSAGE_INFO_WIDTH: f32 = 62.0;
const MESSAGE_TIME_FONT_SIZE: f32 = 12.0;
const MESSAGE_CONTENT_PADDING_RIGHT: f32 = 12.0;
const MENTION_GRADIENT_ANGLE: f32 = 135.0;
const MENTION_HIGHLIGHT_ALPHA: u8 = 12;
const LIST_FOOTER_HEIGHT: f32 = 30.0;
const WELCOME_ICON_BOX: f32 = 64.0;
const WELCOME_ICON_SIZE: f32 = 48.0;
const WELCOME_CUSTOM_ICON_SIZE: f32 = 36.0;
const WELCOME_ICON_ELEVATION: i8 = 10;
const DATE_SEPARATOR_TEXT_PADDING: f32 = 4.0;
const DATE_SEPARATOR_OPACITY: f32 = 0.75;
const COMPOSER_KEY_CONTEXT: &str = "MessageComposer";
const FOCUS_RING_RADIUS: f32 = 6.0;
const CHANNEL_DROP_GROUP: &str = "channel-file-drop-zone";
const LOAD_OLDER_THRESHOLD: usize = 5;
const LOAD_OLDER_DISTANCE: f32 = 400.0;
const FILL_DELAY: Duration = Duration::from_millis(250);

const THREAD_HEADER_CARET_SIZE: f32 = 12.0;
const THREAD_HEADER_CARET_OPACITY: f32 = 0.6;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", SendMessage, Some(COMPOSER_KEY_CONTEXT)),
        KeyBinding::new("escape", CancelReply, Some(COMPOSER_KEY_CONTEXT)),
        KeyBinding::new("enter", SaveEdit, Some(EDIT_KEY_CONTEXT)),
        KeyBinding::new("escape", CancelEdit, Some(EDIT_KEY_CONTEXT)),
    ]);
}

enum LoadState {
    Loading,
    Loaded,
    Failed(SharedString),
}

pub struct MessagePane {
    channel_id: String,
    channel_label: SharedString,
    channel_topic: Option<SharedString>,
    current_user_id: Option<String>,
    rest: RestClient,
    chat_view: WeakEntity<crate::routes::authenticated::ChatView>,
    dm_call_expanded: bool,
    dm_call_active: bool,
    context_menu: Entity<ContextMenu>,
    messages: ChannelMessages,
    blocked_user_ids: HashSet<String>,
    list_state: ListState,
    load_state: LoadState,
    is_loading_older: bool,
    hovered_avatar_message_id: Option<String>,
    hovered_row_id: Option<String>,
    hovered_toolbar_id: Option<String>,
    emoji_picker: Option<OpenEmojiPicker>,
    emoji_picker_closed_at: Option<(PickerTarget, Instant)>,
    revealed_spoilers: HashSet<String>,
    image_viewer: Option<Attachment>,
    pub(crate) custom_reminder: Option<String>,
    sending_email_code: bool,
    email_verify_open: bool,
    rules_modal: Option<(
        Entity<crate::components::space_rules::space_rules_modal::SpaceRulesModal>,
        gpui::Subscription,
    )>,
    pending_schedule_time: Option<chrono::DateTime<chrono::Local>>,
    schedule_picker_open: bool,
    focus_composer_next_frame: bool,
    composer_trigger_bounds: [crate::components::trigger_bounds::TriggerBounds; 3],
    toolbar_picker_bounds: crate::components::trigger_bounds::TriggerBounds,
    plus_trigger_bounds: crate::components::trigger_bounds::TriggerBounds,
    channel_search: Entity<crate::components::channel::channel_search_panel::ChannelSearch>,
    _edit_latest_interceptor: gpui::Subscription,
    message_list_focus: gpui::FocusHandle,
    focused_message_id: Option<String>,
    focus_visible: bool,
    focused_message_bounds: crate::components::trigger_bounds::TriggerBounds,
    weak_self: WeakEntity<MessagePane>,
    draft_loaded: bool,
    last_saved_draft: Option<crate::stores::draft_store::MessageDraft>,
    draft_save: Option<gpui::Task<()>>,
    markdown_cache: HashMap<String, CachedMarkdown>,
    editing_message_id: Option<String>,
    replying_to_id: Option<String>,
    reply_mention: bool,
    composer_input: Entity<InputState>,
    composer_placeholder: SharedString,
    composer_denial: Option<String>,
    edit_input: Entity<InputState>,
    composer_mentions: Option<Entity<crate::components::mention_picker::MentionPicker>>,
    edit_mentions: Option<Entity<crate::components::mention_picker::MentionPicker>>,
    composer_channels: Option<Entity<crate::components::channel_picker::ChannelPicker>>,
    edit_channels: Option<Entity<crate::components::channel_picker::ChannelPicker>>,
    timestamp_picker: Entity<crate::components::expression::timestamp_picker::TimestampPicker>,
    composer_emojis: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    edit_emojis: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    send_error: Option<SharedString>,
    slowmode_ticker: Option<Task<()>>,
    slowmode_shake_started: Option<std::time::Instant>,
    pending_files: Vec<PendingFile>,
    pending_stickers: Vec<mutualzz_protocol::Expression>,
    client_state: Entity<mutualzz_client::ClientState>,
    pending_jump: Option<PendingJump>,
    highlight: Option<(String, Instant)>,
    list_glide: Option<ListGlide>,
    send_flights: Vec<SendFlight>,
    last_typing_sent: Option<Instant>,
    adding_friend_codes: HashSet<String>,
    typing_refresh_at: Option<Instant>,
    _typing_refresh: Task<()>,
    _composer_subscription: gpui::Subscription,
    _paste_subscription: gpui::Subscription,
    composer_snapshot: String,
    hover_toolbar: Entity<HoverToolbar>,
    _load_task: Task<()>,
    _older_task: Task<()>,
    _fill_task: Task<()>,
    waiting_for_nsfw: bool,
    in_thread_panel: bool,
    forum: Option<forum_view::ForumViewState>,
}

struct PendingJump {
    message_id: String,
    pages_loaded: usize,
}

fn search_scope(
    client_state: &Entity<mutualzz_client::ClientState>,
    channel_id: &str,
    cx: &App,
) -> (Option<String>, String) {
    let state = client_state.read(cx);
    let Some(channel) = state.channels.get(channel_id) else {
        return (None, String::new());
    };
    if let Some(space_id) = channel.space_id.clone() {
        let name = state
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| space.name.clone())
            .unwrap_or_else(|| t("chat:unknownSpace").to_owned());
        return (Some(space_id), name);
    }
    let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
    let others: Vec<&mutualzz_protocol::User> = channel
        .recipients
        .iter()
        .flatten()
        .filter(|user| Some(user.id.as_str()) != current_user_id)
        .collect();
    let name = if channel.channel_type == mutualzz_protocol::ChannelType::GroupDm {
        channel
            .name
            .clone()
            .filter(|name| !name.is_empty())
            .or_else(|| {
                let joined = others
                    .iter()
                    .map(|user| user.display_name())
                    .filter(|name| !name.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                (!joined.is_empty()).then_some(joined)
            })
            .unwrap_or_else(|| t("chat:groupDm.title").to_owned())
    } else {
        others
            .first()
            .map(|user| user.display_name().to_owned())
            .unwrap_or_else(|| t("chat:deletedUser").to_owned())
    };
    (None, name)
}

pub struct OpenChannel {
    pub id: String,
    pub label: SharedString,
    pub topic: Option<SharedString>,
}

impl MessagePane {
    pub fn new(
        channel: OpenChannel,
        current_user_id: Option<String>,
        rest: RestClient,
        chat_view: WeakEntity<crate::routes::authenticated::ChatView>,
        client_state: Entity<mutualzz_client::ClientState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let OpenChannel {
            id: channel_id,
            label: channel_label,
            topic: channel_topic,
        } = channel;
        let is_forum = client_state
            .read(cx)
            .channels
            .get(&channel_id)
            .is_some_and(|channel| channel.is_forum());
        if !is_forum
            && client_state
                .read(cx)
                .channels
                .get(&channel_id)
                .is_some_and(|channel| channel.space_id.is_some())
        {
            crate::routes::authenticated::ensure_channel_pins(&rest, &channel_id, cx);
        }
        let (search_space_id, search_scope) = search_scope(&client_state, &channel_id, cx);
        let channel_search = {
            let rest = rest.clone();
            let client_state = client_state.clone();
            let chat_view = chat_view.clone();
            let channel_id = channel_id.clone();
            cx.new(|cx| {
                crate::components::channel::channel_search_panel::ChannelSearch::new(
                    rest,
                    client_state,
                    chat_view,
                    channel_id,
                    search_space_id,
                    search_scope,
                    cx,
                )
            })
        };
        cx.observe(&channel_search, |_pane, _search, cx| cx.notify())
            .detach();
        cx.observe_self(|pane, cx| pane.schedule_draft_save(cx))
            .detach();
        if !is_forum {
            cx.defer_in(window, |pane, window, cx| pane.load_draft(window, cx));
        }
        let message_list_focus = cx.focus_handle().tab_stop(true);
        cx.on_blur(&message_list_focus, window, |pane, _window, cx| {
            pane.focused_message_id = None;
            pane.focus_visible = false;
            cx.notify();
        })
        .detach();
        let edit_latest_pane = cx.weak_entity();
        let edit_latest_interceptor = cx.intercept_keystrokes(move |event, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if event.keystroke.key != "up"
                || modifiers.control
                || modifiers.alt
                || modifiers.shift
                || modifiers.platform
            {
                return;
            }
            let _ = edit_latest_pane.update(cx, |pane, cx| {
                if pane.editing_message_id.is_some()
                    || !pane.composer_input.read(cx).is_focused(window)
                    || !pane.composer_input.read(cx).text().trim().is_empty()
                    || !pane.pending_stickers.is_empty()
                {
                    return;
                }
                cx.stop_propagation();
                pane.request_edit_latest(window, cx);
            });
        });
        let list_state = ListState::new(0, ListAlignment::Bottom, px(600.0));
        list_state.set_follow_mode(FollowMode::Tail);
        let weak_pane = cx.weak_entity();
        list_state.set_scroll_handler(move |event: &ListScrollEvent, _window, cx| {
            if event.visible_range.start <= LOAD_OLDER_THRESHOLD {
                let _ = weak_pane.update(cx, |pane, cx| pane.load_older(cx));
            }
        });

        let markdown_elements = |cx: &mut Context<Self>| -> Rc<dyn mutualzz_ui::InputAtoms> {
            let lookup_chat = chat_view.clone();
            let role_chat = chat_view.clone();
            let role_channel_id = channel_id.clone();
            let lookup_pane = cx.weak_entity();
            let cosmetics_pane = cx.weak_entity();
            let cosmetics_channel_id = channel_id.clone();
            Rc::new(
                MarkdownInputElements::new(
                    rest.clone(),
                    Rc::new(move |user_id: &str, cx: &App| {
                        lookup_chat
                            .upgrade()
                            .and_then(|chat| chat.read(cx).known_user(user_id, cx))
                            .or_else(|| {
                                let pane = lookup_pane.upgrade()?;
                                pane.read(cx)
                                    .messages
                                    .messages()
                                    .iter()
                                    .filter_map(|message| message.author.as_ref())
                                    .find(|author| author.id == user_id)
                                    .cloned()
                            })
                    }),
                    Rc::new(move |role_id: &str, cx: &App| {
                        space_roles(&role_chat, &role_channel_id, cx)
                            .into_iter()
                            .find(|role| role.id == role_id)
                    }),
                )
                .with_member_cosmetics(Rc::new(move |user_id: &str, cx: &App| {
                    let pane = cosmetics_pane.upgrade()?;
                    let state = pane.read(cx).client_state.read(cx);
                    let space_id = state
                        .channels
                        .get(&cosmetics_channel_id)?
                        .space_id
                        .clone()?;
                    state.known_member_cosmetics(&space_id, user_id).cloned()
                })),
            )
        };
        let default_composer_placeholder: SharedString =
            composer_placeholder(&channel_label).into();
        let composer_input = {
            let atoms = markdown_elements(cx);
            cx.new(|cx| {
                if is_forum {
                    InputState::new(cx)
                        .with_placeholder(t("chat:forum.postMessagePlaceholder"))
                        .with_atoms(atoms)
                        .with_multiline(1, None)
                        .with_max_length(mutualzz_client::forums::FORUM_POST_CONTENT_MAX_LENGTH)
                        .with_pasted_files()
                } else {
                    InputState::new(cx)
                        .with_placeholder(default_composer_placeholder.clone())
                        .with_atoms(atoms)
                        .with_multiline(1, None)
                        .with_enter_submits(mutualzz_client::markdown::is_line_inside_code_block)
                        .with_pasted_files()
                }
            })
        };
        let edit_elements = markdown_elements(cx);
        let edit_input = cx.new(|cx| {
            InputState::new(cx)
                .with_atoms(edit_elements)
                .with_multiline(1, None)
                .with_enter_submits(mutualzz_client::markdown::is_line_inside_code_block)
        });
        let pane_client_state = client_state.clone();
        let mention_state = Some(client_state);
        let mention_space_id = mention_state.as_ref().and_then(|state| {
            state
                .read(cx)
                .channels
                .get(&channel_id)
                .and_then(|channel| channel.space_id.clone())
        });
        let mention_picker = |input: &Entity<InputState>, cx: &mut Context<Self>| {
            mention_state.clone().map(|state| {
                let input = input.clone();
                let rest = rest.clone();
                let space_id = mention_space_id.clone();
                let channel_id = channel_id.clone();
                cx.new(|cx| {
                    crate::components::mention_picker::MentionPicker::new(
                        input, state, rest, space_id, channel_id, cx,
                    )
                })
            })
        };
        let composer_mentions = mention_picker(&composer_input, cx);
        let edit_mentions = mention_picker(&edit_input, cx);
        let channel_picker = |input: &Entity<InputState>, cx: &mut Context<Self>| {
            let space_id = mention_space_id.clone()?;
            let input = input.clone();
            let state = pane_client_state.clone();
            Some(cx.new(|cx| {
                crate::components::channel_picker::ChannelPicker::new(input, state, space_id, cx)
            }))
        };
        let composer_channels = channel_picker(&composer_input, cx);
        let edit_channels = channel_picker(&edit_input, cx);
        let timestamp_picker = {
            let input = composer_input.clone();
            cx.new(|cx| {
                crate::components::expression::timestamp_picker::TimestampPicker::new(
                    "composer-timestamp",
                    input,
                    cx,
                )
            })
        };
        let emoji_autocomplete = |input: &Entity<InputState>, cx: &mut Context<Self>| {
            let input = input.clone();
            let state = pane_client_state.clone();
            let rest = rest.clone();
            let channel_id = channel_id.clone();
            cx.new(|cx| {
                crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                    input,
                    state,
                    rest,
                    Some(channel_id),
                    true,
                    cx,
                )
            })
        };
        let composer_emojis = emoji_autocomplete(&composer_input, cx);
        let edit_emojis = emoji_autocomplete(&edit_input, cx);
        let context_menu = ContextMenu::entity(cx);
        if !is_forum {
            window.focus(&composer_input.focus_handle(cx), cx);
        }
        let hover_toolbar = {
            let input = composer_input.clone();
            cx.new(|cx| HoverToolbar::new(input, cx))
        };
        let paste_subscription = cx.subscribe(
            &composer_input,
            |pane, _input, event: &mutualzz_ui::PastedFilesEvent, cx| {
                pane.add_pasted_files(event.0.clone(), cx)
            },
        );
        let composer_subscription = cx.subscribe_in(
            &composer_input,
            window,
            |pane, input, event: &InputStateEvent, window, cx| match event {
                InputStateEvent::Edited => {
                    pane.convert_emoticons(input, window, cx);
                    if !pane.is_forum() {
                        pane.trigger_typing(cx);
                    }
                }
            },
        );

        let forum = is_forum.then(|| {
            let can_post = pane_client_state.read(cx).has_channel_permission(
                &channel_id,
                mutualzz_client::permissions::PERMISSION_SEND_MESSAGES,
            );
            forum_view::ForumViewState::new(
                if can_post {
                    t("chat:forum.searchOrCreate")
                } else {
                    t("chat:forum.searchPosts")
                }
                .into(),
                cx,
            )
        });
        let forum_post_parent = {
            let state = pane_client_state.read(cx);
            state
                .is_forum_post(&channel_id)
                .then(|| state.channels.get(&channel_id)?.parent_id.clone())
                .flatten()
        };
        if let Some(parent_id) = forum_post_parent {
            crate::stores::forum_queries::ensure_forum(&rest, &parent_id, cx);
        }
        if is_forum {
            crate::stores::forum_queries::ensure_forum(&rest, &channel_id, cx);
            crate::stores::forum_queries::ensure_forum_posts(&rest, &channel_id, cx);
        }
        let cached = (!is_forum)
            .then(|| message_store::take(&channel_id, cx))
            .flatten();
        let mut pane = Self {
            messages: ChannelMessages::new(channel_id.clone()),
            blocked_user_ids: pane_client_state.read(cx).blocked_user_ids(),
            channel_id,
            channel_label,
            channel_topic,
            current_user_id,
            rest,
            chat_view,
            dm_call_expanded: true,
            dm_call_active: false,
            context_menu,
            list_state,
            load_state: LoadState::Loading,
            is_loading_older: false,
            hovered_avatar_message_id: None,
            hovered_row_id: None,
            hovered_toolbar_id: None,
            emoji_picker: None,
            emoji_picker_closed_at: None,
            revealed_spoilers: HashSet::new(),
            image_viewer: None,
            custom_reminder: None,
            sending_email_code: false,
            email_verify_open: false,
            rules_modal: None,
            pending_schedule_time: None,
            schedule_picker_open: false,
            focus_composer_next_frame: false,
            composer_trigger_bounds: [
                crate::components::trigger_bounds::trigger_bounds(),
                crate::components::trigger_bounds::trigger_bounds(),
                crate::components::trigger_bounds::trigger_bounds(),
            ],
            toolbar_picker_bounds: crate::components::trigger_bounds::trigger_bounds(),
            plus_trigger_bounds: crate::components::trigger_bounds::trigger_bounds(),
            channel_search,
            _edit_latest_interceptor: edit_latest_interceptor,
            message_list_focus,
            focused_message_id: None,
            focus_visible: false,
            focused_message_bounds: crate::components::trigger_bounds::trigger_bounds(),
            weak_self: cx.weak_entity(),
            draft_loaded: false,
            last_saved_draft: None,
            draft_save: None,
            markdown_cache: HashMap::new(),
            editing_message_id: None,
            replying_to_id: None,
            reply_mention: true,
            composer_snapshot: String::new(),
            composer_placeholder: default_composer_placeholder,
            composer_denial: None,
            composer_input,
            edit_input,
            composer_mentions,
            edit_mentions,
            composer_channels,
            edit_channels,
            timestamp_picker,
            composer_emojis,
            edit_emojis,
            send_error: None,
            slowmode_ticker: None,
            slowmode_shake_started: None,
            pending_files: Vec::new(),
            pending_stickers: Vec::new(),
            client_state: pane_client_state,
            pending_jump: None,
            highlight: None,
            list_glide: None,
            send_flights: Vec::new(),
            last_typing_sent: None,
            adding_friend_codes: HashSet::new(),
            typing_refresh_at: None,
            _typing_refresh: Task::ready(()),
            _composer_subscription: composer_subscription,
            _paste_subscription: paste_subscription,
            hover_toolbar,
            _load_task: Task::ready(()),
            _older_task: Task::ready(()),
            _fill_task: Task::ready(()),
            waiting_for_nsfw: false,
            in_thread_panel: false,
            forum,
        };
        if is_forum {
            pane.load_state = LoadState::Loaded;
            return pane;
        }
        match cached {
            Some((messages, anchor)) => {
                pane.messages = messages;
                pane.list_state.reset(pane.messages.messages().len());
                pane.restore_scroll(anchor.as_ref());
                pane.load_state = LoadState::Loaded;
                pane.start_refreshing(cx);
            }
            None => pane.start_loading(cx),
        }
        pane
    }

    pub fn has_message(&self, message_id: &str) -> bool {
        self.messages
            .messages()
            .iter()
            .any(|message| message.id == message_id)
    }

    pub fn channel_id(&self) -> &str {
        &self.channel_id
    }

    pub fn author_ids(&self) -> Vec<String> {
        self.messages.author_ids()
    }

    fn scroll_anchor(&self) -> Option<ScrollAnchor> {
        if self.list_state.is_following_tail() {
            return None;
        }
        let top = self.list_state.logical_scroll_top();
        self.messages
            .messages()
            .get(top.item_ix)
            .map(|message| ScrollAnchor {
                message_id: message.id.clone(),
                offset_in_item: top.offset_in_item,
            })
    }

    fn restore_scroll(&self, anchor: Option<&ScrollAnchor>) {
        let target = anchor.and_then(|anchor| {
            self.messages
                .message_index(&anchor.message_id)
                .map(|item_ix| ListOffset {
                    item_ix,
                    offset_in_item: anchor.offset_in_item,
                })
        });
        match target {
            Some(offset) => self.list_state.scroll_to(offset),
            None => self.list_state.scroll_to_end(),
        }
    }

    pub fn stash(&mut self, cx: &mut App) {
        if self.is_forum() {
            return;
        }
        self.save_draft(cx);
        if !matches!(self.load_state, LoadState::Loaded) {
            return;
        }
        let anchor = self.scroll_anchor();
        let messages = std::mem::replace(
            &mut self.messages,
            ChannelMessages::new(self.channel_id.clone()),
        );
        message_store::stash(messages, anchor, cx);
    }

    pub(crate) fn quick_reaction_items(
        &self,
        limit: usize,
        cx: &mut App,
    ) -> Vec<QuickReactionItem> {
        let preferences = account_settings_store::messages(cx).clone();
        let recents = cx.global::<RecentEmojiStore>().recents.clone();
        quick_reaction_items(&preferences, &recents, &self.rest, limit, cx)
    }

    pub(crate) fn quick_react(
        &mut self,
        message_id: String,
        item: &QuickReactionItem,
        cx: &mut Context<Self>,
    ) {
        if let QuickReactionKind::Standard { emoji, tone, .. } = &item.kind {
            cx.update_global::<RecentEmojiStore, _>(|store, _cx| {
                store.add_standard(emoji.unified, *tone);
            });
        }
        self.toggle_reaction(message_id, item.reaction(), cx);
    }

    pub(crate) fn begin_reply(&mut self, message_id: String, cx: &mut Context<Self>) {
        self.replying_to_id = Some(message_id);
        self.reply_mention = account_settings_store::messages(cx).reply_with_mention;
        self.editing_message_id = None;
        self.send_error = None;
        cx.notify();
    }

    fn reveal_spoiler(&mut self, attachment_id: String, cx: &mut Context<Self>) {
        self.revealed_spoilers.insert(attachment_id);
        cx.notify();
    }

    fn toggle_member_list(&self, cx: &mut Context<Self>) {
        let _ = self
            .chat_view
            .update(cx, |chat, cx| chat.toggle_member_list(cx));
    }

    pub(super) fn channel_permissions(&self, cx: &App) -> Option<u64> {
        self.client_state
            .read(cx)
            .own_channel_permissions(&self.channel_id)
    }

    pub(super) fn channel_allows(&self, permission: u64, cx: &App) -> bool {
        self.client_state
            .read(cx)
            .has_channel_permission(&self.channel_id, permission)
    }

    pub(crate) fn toggle_pinned(
        &mut self,
        message_id: String,
        pinned: bool,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request_id = message_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.set_message_pinned(&channel_id, &request_id, pinned)
                .await
        });
        cx.spawn(async move |pane, cx| {
            if request.await.is_err() {
                return false;
            }
            let _ = pane.update(cx, |pane, cx| {
                crate::routes::authenticated::invalidate_channel_pins(&pane.channel_id, cx);
                let updated = pane
                    .messages
                    .messages()
                    .iter()
                    .find(|message| message.id == message_id)
                    .cloned();
                if let Some(mut message) = updated {
                    message.pinned = pinned;
                    pane.apply_event(MessageEvent::Updated(message), cx);
                }
            });
            true
        })
    }

    pub(crate) fn open_message_report(&mut self, message_id: String, cx: &mut Context<Self>) {
        let _ = self.chat_view.update(cx, |chat, cx| {
            chat.open_report("message", message_id, &t("chat:report.thisMessage"), cx)
        });
    }

    fn show_message_context_menu(
        &mut self,
        target: MessageMenuTarget,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut target = target;
        let is_sent = self.messages.queued_status(&target.id).is_none();
        let is_ephemeral = self
            .messages
            .messages()
            .iter()
            .any(|message| message.id == target.id && message.is_ephemeral());
        target.link = (is_sent && !is_ephemeral).then(|| {
            let space_id = self
                .client_state
                .read(cx)
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.space_id.clone());
            mutualzz_client::app_url::build_message_url(
                space_id.as_deref(),
                &self.channel_id,
                &target.id,
            )
        });
        let author_can_delete = self
            .messages
            .messages()
            .iter()
            .find(|message| message.id == target.id)
            .is_none_or(mutualzz_client::system_channel::author_can_delete);
        target.can_delete = (target.is_own && author_can_delete)
            || self
                .channel_permissions(cx)
                .is_some_and(|permissions| has_permission(permissions, PERMISSION_MANAGE_MESSAGES));
        target.can_pin = self.channel_allows(PERMISSION_PIN_MESSAGES, cx);
        target.thread_action = self.message_thread_action(&target.id, cx);
        if is_sent && self.channel_allows(PERMISSION_ADD_REACTIONS, cx) {
            target.quick_reactions = self.quick_reaction_items(MENU_QUICK_REACTION_LIMIT, cx);
        }
        let inbox = is_sent
            .then(|| self.chat_view.upgrade())
            .flatten()
            .map(|chat| {
                let client_state = chat.read(cx).client_state().clone();
                let inbox = &client_state.read(cx).inbox;
                let is_bookmarked = inbox.bookmarks.has(&target.id);
                let has_reminder = inbox.reminders.has(&target.id);
                MessageInboxState {
                    client_state,
                    is_bookmarked,
                    has_reminder,
                }
            });
        let entries = message_context_menu(target, inbox, cx.weak_entity());
        self.context_menu.update(cx, |menu, cx| {
            menu.show(position, message_menu_elevation(), entries, window, cx)
        });
    }

    pub fn apply_event(&mut self, event: MessageEvent, cx: &mut Context<Self>) {
        self.record_incoming_flight(&event);
        let Some(change) = self.messages.apply(event, self.current_user_id.as_deref()) else {
            return;
        };
        match change {
            MessageChange::Inserted(index) => self.list_state.splice(index..index, 1),
            MessageChange::Updated(index) => self.list_state.splice(index..index + 1, 1),
            MessageChange::Removed(index) => self.list_state.splice(index..index + 1, 0),
        }
        cx.notify();
    }

    pub fn set_current_user_id(&mut self, current_user_id: Option<String>) {
        self.current_user_id = current_user_id;
    }

    fn toggle_reaction(
        &mut self,
        message_id: String,
        emoji: ReactionEmoji,
        cx: &mut Context<Self>,
    ) {
        if self.current_user_id.is_none() {
            return;
        }
        let Some(message_index) = self.messages.message_index(&message_id) else {
            return;
        };
        let previous_reactions = self.messages.messages()[message_index].reactions.clone();
        let Some(added) = self.messages.toggle_reaction(&message_id, &emoji) else {
            return;
        };
        self.list_state.splice(message_index..message_index + 1, 1);

        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let message_id_for_request = message_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            if added {
                rest.add_reaction(&channel_id, &message_id_for_request, &emoji)
                    .await
            } else {
                rest.remove_reaction(&channel_id, &message_id_for_request, &emoji)
                    .await
            }
        });
        let message_id_for_error = message_id.clone();
        cx.spawn(async move |pane, cx| {
            if let Err(error) = request.await {
                let _ = pane.update(cx, |pane, cx| {
                    if pane
                        .messages
                        .replace_reactions(&message_id_for_error, previous_reactions)
                        && let Some(index) = pane.messages.message_index(&message_id_for_error)
                    {
                        pane.list_state.splice(index..index + 1, 1);
                    }
                    pane.send_error = Some(
                        t_args(
                            "chat:message.reactionFailed",
                            &[("error", &format!("{error:#}"))],
                        )
                        .into(),
                    );
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn toggle_emoji_picker(
        &mut self,
        message_id: String,
        trigger: Option<gpui::Bounds<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = PickerTarget::Reaction(message_id);
        let Some(trigger) = trigger else {
            return;
        };
        if self.picker_is_open_for(&target) || self.picker_recently_closed(&target) {
            self.close_emoji_picker(cx);
            return;
        }
        let viewport = window.viewport_size();
        let trigger_left = f32::from(trigger.left());
        let trigger_top = f32::from(trigger.top());
        let trigger_bottom = f32::from(trigger.bottom());
        let anchor_right = trigger_left + PICKER_ANCHOR_OFFSET;
        let mut top = trigger_top - PICKER_SIZE - PICKER_MARGIN;
        let mut left = anchor_right - PICKER_SIZE;
        if top < PICKER_MARGIN {
            top = trigger_bottom + PICKER_MARGIN;
        }
        if left < PICKER_MARGIN {
            left = PICKER_MARGIN;
        }
        if left + PICKER_SIZE > f32::from(viewport.width) - PICKER_MARGIN {
            left = f32::from(viewport.width) - PICKER_SIZE - PICKER_MARGIN;
        }
        self.open_emoji_picker(
            target,
            gpui::point(px(left), px(top)),
            PickerTab::Emoji,
            window,
            cx,
        );
    }

    fn picker_is_open_for(&self, target: &PickerTarget) -> bool {
        self.emoji_picker
            .as_ref()
            .is_some_and(|open| &open.target == target)
    }

    fn picker_recently_closed(&self, target: &PickerTarget) -> bool {
        self.emoji_picker_closed_at
            .as_ref()
            .is_some_and(|(closed_target, closed_at)| {
                closed_target == target && closed_at.elapsed() < PICKER_REOPEN_GUARD
            })
    }

    fn open_emoji_picker(
        &mut self,
        target: PickerTarget,
        position: gpui::Point<gpui::Pixels>,
        tab: PickerTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let sticker_channel = Some(self.channel_id.clone());
        let custom_channel = Some(self.channel_id.clone());
        let is_reaction = matches!(target, PickerTarget::Reaction(_));
        let emoji_only = is_reaction || self.is_forum();
        let picker = cx.new(|cx| {
            let picker = EmojiPicker::new(tab, window, cx).with_custom_emojis(
                rest.clone(),
                client_state.clone(),
                custom_channel,
                cx,
            );
            if emoji_only {
                picker.emoji_only()
            } else {
                picker
                    .with_media(rest, client_state, cx)
                    .with_sticker_channel(sticker_channel, cx)
            }
        });
        let event_target = target.clone();
        let subscription = cx.subscribe_in(
            &picker,
            window,
            move |pane, _picker, event: &EmojiPickerEvent, window, cx| match event {
                EmojiPickerEvent::Selected { emoji, tone } => {
                    match &event_target {
                        PickerTarget::Reaction(message_id) => {
                            let value = unified_to_emoji(unified_for(emoji, *tone));
                            pane.toggle_reaction(
                                message_id.clone(),
                                ReactionEmoji::Unicode { value },
                                cx,
                            );
                        }
                        PickerTarget::Composer => {
                            if let Some(shortcode) = composer_shortcode(emoji, *tone) {
                                pane.composer_input.update(cx, |input, cx| {
                                    input.insert_text(&shortcode, window, cx);
                                });
                            }
                            window.focus(&pane.composer_input.focus_handle(cx), cx);
                        }
                    }
                    pane.close_emoji_picker(cx);
                }
                EmojiPickerEvent::SelectedCustom(expression) => {
                    match &event_target {
                        PickerTarget::Reaction(message_id) => {
                            pane.toggle_reaction(
                                message_id.clone(),
                                ReactionEmoji::Expression {
                                    expression: expression.clone(),
                                },
                                cx,
                            );
                        }
                        PickerTarget::Composer => {
                            let token = if expression.animated {
                                format!("<a:{}:{}>", expression.name, expression.id)
                            } else {
                                format!("<:{}:{}>", expression.name, expression.id)
                            };
                            pane.composer_input.update(cx, |input, cx| {
                                input.insert_text(&token, window, cx);
                            });
                            window.focus(&pane.composer_input.focus_handle(cx), cx);
                        }
                    }
                    pane.close_emoji_picker(cx);
                }
                EmojiPickerEvent::Dismissed => pane.close_emoji_picker(cx),
                EmojiPickerEvent::Gif(gif) => {
                    pane.close_emoji_picker(cx);
                    if event_target == PickerTarget::Composer {
                        let send_url = if gif.url.contains("klipy.com") {
                            format!("https://klipy.com/gifs/{}", gif.slug)
                        } else {
                            gif.url.clone()
                        };
                        pane.submit_message(Some(send_url), window, cx);
                    }
                }
                EmojiPickerEvent::ToggleFavoriteGif(entry) => {
                    let current = account_settings_store::messages(cx).favorite_gifs.clone();
                    let next = mutualzz_client::toggle_favorite_gif(&current, entry);
                    let _ = pane.chat_view.update(cx, |chat, cx| {
                        chat.handle_messages_action(
                            MessagesAction::Patch(mutualzz_protocol::MessagePreferencesPatch {
                                favorite_gifs: Some(next),
                                ..mutualzz_protocol::MessagePreferencesPatch::default()
                            }),
                            cx,
                        );
                    });
                }
                EmojiPickerEvent::Sticker(sticker) => {
                    if event_target == PickerTarget::Composer {
                        pane.add_sticker(sticker.clone(), cx);
                    }
                    pane.close_emoji_picker(cx);
                }
            },
        );
        self.emoji_picker = Some(OpenEmojiPicker {
            target,
            position,
            picker,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn close_emoji_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.emoji_picker.take() {
            self.emoji_picker_closed_at = Some((open.target, Instant::now()));
            cx.notify();
        }
    }

    pub(crate) fn confirm_delete_message(
        &mut self,
        message_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pane = cx.weak_entity();
        crate::components::modals::delete_confirm::confirm_delete(
            crate::components::modals::delete_confirm::DeleteRequest {
                modal_id: format!("delete-message-{message_id}"),
                title: t("chat:actions.deleteMessage").into(),
                description: t("chat:message.deleteConfirm").into(),
                on_confirm: Rc::new(move |_window, cx| {
                    pane.update(cx, |pane, cx| pane.delete_message(message_id.clone(), cx))
                        .unwrap_or_else(|_| Task::ready(false))
                }),
            },
            window,
            cx,
        );
    }

    pub(crate) fn delete_message(
        &mut self,
        message_id: String,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_message(&channel_id, &message_id).await
        });
        cx.spawn(async move |pane, cx| {
            let Err(error) = request.await else {
                return true;
            };
            let _ = pane.update(cx, |pane, cx| {
                pane.send_error = Some(
                    t_args(
                        "chat:message.deleteFailed",
                        &[("error", &format!("{error:#}"))],
                    )
                    .into(),
                );
                cx.notify();
            });
            false
        })
    }
}

impl MessagePane {
    fn header_markdown(
        &self,
        key: &str,
        source: &str,
        look: MarkdownLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blocks = parse_markdown_with_role(source, look.role);
        let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
            space_roles(&self.chat_view, &self.channel_id, cx)
        } else {
            Vec::new()
        };
        let (users, member_names, member_cosmetics) = mention_users(
            &blocks,
            self.messages.messages(),
            &self.client_state,
            &self.channel_id,
            cx,
        );
        markdown_renderer(
            &blocks,
            MarkdownContext {
                key,
                rest: &self.rest,
                users: &users,
                member_names: Some(&member_names),
                member_cosmetics: Some(&member_cosmetics),
                roles: &roles,
                text_color: look.text_color,
                font_weight: None,
                level: look.level,
                emoji_only: false,
                font_scale: 1.0,
                on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                    self.chat_view.clone(),
                )),
                block_effect: None,
                block_fill: None,
                line_clamp: Some(1),
                line_height: None,
            },
            window,
            cx,
        )
    }

    fn custom_reminder_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let message_id = self.custom_reminder.clone()?;
        let existing = self
            .client_state
            .read(cx)
            .inbox
            .reminders
            .get(&message_id)
            .filter(|reminder| reminder.fired_at.is_none())
            .and_then(|reminder| chrono::DateTime::parse_from_rfc3339(&reminder.remind_at).ok())
            .map(|time| time.with_timezone(&chrono::Local));
        let close_pane = cx.weak_entity();
        let done_pane = cx.weak_entity();
        let state = self.client_state.clone();
        let save_id = message_id.clone();
        Some(
            crate::components::modals::custom_reminder_modal::custom_reminder_modal(
                crate::components::modals::custom_reminder_modal::CustomReminderProps {
                    id: SharedString::from(format!("custom-reminder-{message_id}")),
                    existing,
                    on_save: Rc::new(move |time, cx| {
                        crate::stores::inbox_store::schedule_reminder(
                            &state,
                            &save_id,
                            mutualzz_client::datetime_local::iso_string(
                                time.with_timezone(&chrono::Utc),
                            ),
                            cx,
                        )
                    }),
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close_pane.update(cx, |pane, cx| {
                            pane.custom_reminder = None;
                            cx.notify();
                        });
                    }),
                    on_done: Rc::new(move |cx| {
                        let _ = done_pane.update(cx, |pane, cx| {
                            pane.custom_reminder = None;
                            cx.notify();
                        });
                    }),
                },
                window,
                cx,
            ),
        )
    }
}

impl Render for MessagePane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_send_denial(cx);
        self.sync_blocked_users(cx);
        if self.waiting_for_nsfw && !self.is_nsfw_locked(cx) {
            self.waiting_for_nsfw = false;
            self.start_loading(cx);
        }
        self.advance_send_flights(window);
        if self.focus_composer_next_frame {
            self.focus_composer_next_frame = false;
            window.focus(&self.composer_input.focus_handle(cx), cx);
        }
        let viewer_pane = cx.weak_entity();
        let image_viewer_modal = self.image_viewer.as_ref().map(|attachment| {
            image_viewer(
                attachment,
                Rc::new(move |_window, cx| {
                    let _ = viewer_pane.update(cx, |pane, cx| {
                        pane.image_viewer = None;
                        cx.notify();
                    });
                }),
                window,
                cx,
            )
        });
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let voice_chat_header = self.voice_chat_header(window, cx);
        let is_voice_chat = voice_chat_header.is_some();
        let member_list_data = self
            .chat_view
            .upgrade()
            .filter(|_chat| !is_voice_chat && !self.in_thread_panel)
            .filter(|chat| chat.read(cx).member_list_visible(cx))
            .and_then(|chat| chat.read(cx).member_list_data(cx))
            .map(|data| crate::components::member_list::MemberListData {
                on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                    self.chat_view.clone(),
                )),
                ..data
            });
        let is_direct_message = self.channel_label.starts_with('@');
        let dm_data = self
            .chat_view
            .upgrade()
            .and_then(|chat| chat.read(cx).dm_view_data(&self.channel_id, cx));
        let is_dm_view = dm_data.is_some();
        let mut dm_call = dm_data.as_ref().map(|_data| self.dm_call_parts(cx));
        let is_forum = self.is_forum();
        let channel_search = self.channel_search.clone();
        let mut search_panel = (!self.in_thread_panel && !is_forum)
            .then(|| channel_search.update(cx, |search, cx| search.panel_element(window, cx)));
        let search_results = (!self.in_thread_panel
            && !is_forum
            && channel_search.read(cx).submitted())
        .then(|| channel_search.update(cx, |search, cx| search.results_element(window, cx)));
        let thread_side_panel = (!self.in_thread_panel)
            .then(|| self.chat_view.upgrade())
            .flatten()
            .and_then(|chat| chat.read(cx).thread_pane_for(&self.channel_id, cx));
        let thread_panel_header = self.in_thread_panel.then(|| self.thread_panel_header(cx));
        let thread_panel_width = cx
            .global::<crate::stores::app_store::AppStore>()
            .thread_panel_width;
        let thread_resize_bar = thread_side_panel.is_some().then(|| {
            use crate::components::panel_resize_bar::{
                PanelResizeBarProps, ResizeEdge, panel_resize_bar,
            };
            use crate::stores::app_store::AppStore;
            panel_resize_bar(
                PanelResizeBarProps {
                    id: "thread-panel-resize".into(),
                    edge: ResizeEdge::Left,
                    width: thread_panel_width,
                    disabled: false,
                    measure_parent: true,
                    on_resize: std::rc::Rc::new(|width, cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.set_thread_panel_width(width)
                        });
                    }),
                    on_reset: Some(std::rc::Rc::new(|cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.reset_thread_panel_width();
                            store.save();
                        });
                    })),
                    on_finish: std::rc::Rc::new(|cx| cx.global::<AppStore>().save()),
                },
                window,
                cx,
            )
        });
        let showing_search_results = search_results.is_some();
        let dm_search_panel = if is_dm_view {
            search_panel.take()
        } else {
            None
        };
        let dm_header =
            dm_data
                .as_ref()
                .zip(dm_call.take())
                .map(|(data, (call_header, call_view))| {
                    let toggle_pane = cx.weak_entity();
                    let call_view = call_view.map(|view| {
                        crate::components::dm_channel::dm_call_view::dm_call_view(view, window, cx)
                    });
                    paper(
                        PaperProps {
                            elevation: crate::components::paper::embossed(5, 0),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .shadow_none()
                    .border_l_0()
                    .border_r_0()
                    .border_t_0()
                    .flex_col()
                    .flex_none()
                    .overflow_hidden()
                    .child(dm_channel_header(
                        data,
                        member_list_visible_for_dm(&self.chat_view, cx),
                        Rc::new(move |_window, cx| {
                            let _ = toggle_pane.update(cx, |pane, cx| pane.toggle_member_list(cx));
                        }),
                        {
                            let channel_id = self.channel_id.clone();
                            Rc::new(move |_window, cx| {
                                crate::routes::authenticated::open_group_dm_add_recipient(
                                    channel_id.clone(),
                                    cx,
                                )
                            })
                        },
                        call_header,
                        dm_search_panel.unwrap_or_else(|| div().into_any_element()),
                        cx,
                    ))
                    .children(call_view)
                    .into_any_element()
                });
        let dm_member_list = dm_data
            .as_ref()
            .filter(|data| {
                !showing_search_results
                    && data.is_group
                    && member_list_visible_for_dm(&self.chat_view, cx)
            })
            .map(|data| dm_group_member_list(data, window, cx).into_any_element());
        let header_name: SharedString = self
            .channel_label
            .strip_prefix("# ")
            .map(SharedString::from)
            .unwrap_or_else(|| self.channel_label.clone());
        let header_name_element = if is_direct_message {
            div().child(header_name).into_any_element()
        } else {
            self.header_markdown(
                "channel-header-name",
                &header_name,
                MarkdownLook {
                    role: MarkdownRole::Label,
                    level: Some(TypographyLevel::LabelSm),
                    text_color: cx.theme().typography.colors.primary,
                },
                window,
                cx,
            )
        };
        let topic_element = self.channel_topic.clone().map(|topic| {
            self.header_markdown(
                "channel-header-topic",
                &topic,
                MarkdownLook {
                    role: MarkdownRole::Channel,
                    level: Some(TypographyLevel::BodyMd),
                    text_color: cx.theme().typography.colors.primary,
                },
                window,
                cx,
            )
        });
        let member_list_visible = self
            .chat_view
            .upgrade()
            .is_some_and(|chat| chat.read(cx).member_list_visible(cx));
        let thread_kind = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .filter(|channel| channel.is_thread())
            .map(|channel| (channel.is_private_thread(), channel.parent_id.clone()));
        let is_forum_post_header = self.client_state.read(cx).is_forum_post(&self.channel_id);
        let header_custom_icon = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .filter(|channel| !channel.is_thread())
            .and_then(|channel| stored_channel_custom_icon(channel, cx));
        let thread_parent_link = thread_kind
            .as_ref()
            .and_then(|(_is_private, parent_id)| parent_id.clone())
            .and_then(|parent_id| {
                let parent_name = self
                    .client_state
                    .read(cx)
                    .channels
                    .get(&parent_id)
                    .and_then(|parent| parent.name.clone())?;
                Some((parent_id, parent_name))
            })
            .map(|(parent_id, parent_name)| {
                let parent_icon = self
                    .client_state
                    .read(cx)
                    .channels
                    .get(&parent_id)
                    .and_then(|parent| channel_entity_icon(parent, HEADER_ICON_SIZE, cx));
                let parent_name_element = self.header_markdown(
                    "thread-header-parent-name",
                    &parent_name,
                    MarkdownLook {
                        role: MarkdownRole::Label,
                        level: Some(TypographyLevel::LabelSm),
                        text_color: cx.theme().typography.colors.secondary,
                    },
                    window,
                    cx,
                );
                let navigate_chat = self.chat_view.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_none()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .id("thread-header-parent")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .cursor_pointer()
                            .on_click(move |_event, window, cx| {
                                let _ = navigate_chat.update(cx, |chat, cx| {
                                    chat.open_channel_by_id(&parent_id, window, cx)
                                });
                            })
                            .children(parent_icon)
                            .child(
                                div()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(cx.theme().typography.colors.secondary)
                                    .whitespace_nowrap()
                                    .child(parent_name_element),
                            ),
                    )
                    .child(div().opacity(THREAD_HEADER_CARET_OPACITY).child(icon_slot(
                        THREAD_HEADER_CARET_SIZE,
                        Icon::new(IconName::CaretRight).weight(Weight::Bold),
                    )))
            });
        let threads_trigger = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .filter(|channel| {
                channel.channel_type == mutualzz_protocol::ChannelType::Text
                    && channel.space_id.is_some()
            })
            .and_then(|_channel| self.chat_view.upgrade())
            .map(|chat| {
                let bounds = chat.read(cx).threads_trigger_bounds.clone();
                let toggle_chat = self.chat_view.clone();
                let channel_id = self.channel_id.clone();
                Tooltip::new(
                    "channel-threads-tooltip",
                    crate::components::tooltip::props(t("chat:threads.title")),
                )
                .child(crate::components::trigger_bounds::track_trigger_bounds(
                    &bounds,
                    IconButton::new(
                        "channel-threads",
                        Icon::new(IconName::ChatsCircle).weight(Weight::Fill),
                        icon_button::default_props(cx),
                    )
                    .aria_label(t("chat:threads.title"))
                    .on_click(move |_event, _window, cx| {
                        let channel_id = channel_id.clone();
                        let _ = toggle_chat
                            .update(cx, |chat, cx| chat.toggle_threads_popover(channel_id, cx));
                    }),
                ))
            });
        let pins_trigger = self
            .chat_view
            .upgrade()
            .filter(|_chat| !is_forum)
            .map(|chat| {
                let bounds = chat.read(cx).pins_trigger_bounds.clone();
                let toggle_chat = self.chat_view.clone();
                let channel_id = self.channel_id.clone();
                Tooltip::new(
                    "channel-pins-tooltip",
                    crate::components::tooltip::props(t("chat:header.pins")),
                )
                .child(crate::components::trigger_bounds::track_trigger_bounds(
                    &bounds,
                    IconButton::new(
                        "channel-pins",
                        Icon::new(IconName::PushPin).weight(Weight::Fill),
                        icon_button::default_props(cx),
                    )
                    .aria_label(t("chat:header.pins"))
                    .on_click(move |_event, _window, cx| {
                        let channel_id = channel_id.clone();
                        let _ = toggle_chat.update(cx, |chat, cx| chat.toggle_pins(channel_id, cx));
                    }),
                ))
            });
        let typing_indicator = self.typing_indicator(window, cx);
        let schedule_banner = self
            .pending_schedule_time
            .filter(|_| self.editing_message_id.is_none());
        let has_banner = self.replying_to_id.is_some() || schedule_banner.is_some();
        let scheduled_here = self
            .client_state
            .read(cx)
            .inbox
            .scheduled_messages
            .for_channel(&self.channel_id)
            .len();
        if self
            .client_state
            .read(cx)
            .slowmode_remaining_seconds(&self.channel_id)
            > 0
            || self.own_timeout_ends_at(cx).is_some()
            || self
                .own_verification_block(cx)
                .is_some_and(|block| block.ends_at.is_some())
        {
            self.ensure_slowmode_ticker(cx);
        }
        let timeout_notice = self
            .timeout_notice(cx)
            .or_else(|| self.verification_wait_notice(cx));
        let rules_notice = self
            .rules_space_id(cx)
            .filter(|_| timeout_notice.is_none())
            .map(|space_id| self.rules_notice(space_id, cx));
        let email_notice = rules_notice.is_none() && self.needs_email_verification(cx);
        let preview_notice = self
            .preview_target(cx)
            .filter(|_| timeout_notice.is_none() && rules_notice.is_none() && !email_notice)
            .map(|(space_id, target_id)| self.preview_notice(space_id, target_id, cx));
        let slowmode_notice = self.slowmode_notice(cx).filter(|_| {
            timeout_notice.is_none()
                && rules_notice.is_none()
                && !email_notice
                && preview_notice.is_none()
        });
        let (thread_notice, thread_locked_out) = {
            let state = self.client_state.read(cx);
            match state
                .channels
                .get(&self.channel_id)
                .filter(|channel| channel.is_thread())
            {
                Some(channel) => {
                    let is_forum_post = state.is_forum_post(&self.channel_id);
                    let notice = if channel.thread_locked() {
                        Some(t(&mutualzz_client::threads::thread_label_key(
                            is_forum_post,
                            "lockedNotice",
                        )))
                    } else if channel.thread_archived() {
                        Some(t(&mutualzz_client::threads::thread_label_key(
                            is_forum_post,
                            "archivedNotice",
                        )))
                    } else {
                        None
                    };
                    (
                        notice,
                        (channel.thread_locked() && !state.can_manage_threads(&self.channel_id))
                            || (self.in_thread_panel
                                && !state.has_channel_permission(
                                    &self.channel_id,
                                    mutualzz_client::permissions::PERMISSION_SEND_MESSAGES,
                                )),
                    )
                }
                None => (None, false),
            }
        };
        let slowmode_shake = self.slowmode_shake_offset(window);
        let has_upload_tray = !self.pending_files.is_empty() && self.editing_message_id.is_none();
        let can_drop_files =
            !is_forum && self.editing_message_id.is_none() && self.can_attach_files(cx);
        let replying_to_other = self.replying_to_id.as_ref().is_some_and(|message_id| {
            self.messages
                .messages()
                .iter()
                .find(|message| &message.id == message_id)
                .is_some_and(|message| {
                    message.author_id.is_none()
                        || message.author_id.as_deref() != self.current_user_id.as_deref()
                })
        });
        let reply_mention = self.reply_mention;
        let replying_to_label: Option<SharedString> =
            self.replying_to_id.as_ref().and_then(|message_id| {
                self.messages
                    .messages()
                    .iter()
                    .find(|message| &message.id == message_id)
                    .map(|message| {
                        let author = message.author.as_ref().map_or_else(
                            || t("chat:unknown"),
                            |author| author.display_name().to_owned(),
                        );
                        t_args("chat:reply.banner", &[("name", &author)]).into()
                    })
            });
        let body = if is_forum {
            self.forum_body(window, cx)
        } else {
            match &self.load_state {
                LoadState::Loading => div()
                    .w_full()
                    .child(
                        crate::components::skeletons::message_skeleton::message_list_skeleton(
                            "initial",
                            mutualzz_i18n::t("chat:loading"),
                            crate::components::skeletons::message_skeleton::INITIAL_GROUP_COUNT,
                        ),
                    )
                    .into_any_element(),
                LoadState::Failed(error) => div()
                    .p_4()
                    .text_color(colors.danger)
                    .child(error.clone())
                    .into_any_element(),
                LoadState::Loaded => {
                    let list_ring = self.message_list_focus.is_focused(window)
                        && self.focused_message_id.is_none()
                        && window.last_input_was_keyboard();
                    let primary = colors.primary;
                    let list_channel_name = self
                        .client_state
                        .read(cx)
                        .channels
                        .get(&self.channel_id)
                        .and_then(|channel| channel.name.as_deref())
                        .map(channel_name_plain)
                        .unwrap_or_default();
                    div()
                        .id("message-list")
                        .role(gpui::accesskit::Role::Region)
                        .aria_label(t_args(
                            "chat:messageList.label",
                            &[("name", &list_channel_name)],
                        ))
                        .track_focus(&self.message_list_focus)
                        .relative()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_h_0()
                        .on_key_down(cx.listener(|pane, event: &gpui::KeyDownEvent, window, cx| {
                            pane.handle_list_key(event, window, cx)
                        }))
                        .child(if self.messages.messages().is_empty() {
                            div()
                                .id("message-list-empty")
                                .size_full()
                                .flex()
                                .flex_col()
                                .justify_end()
                                .overflow_y_scroll()
                                .when(!self.messages.has_more_history(), |column| {
                                    column.child(self.list_welcome(window, cx))
                                })
                                .child(div().flex_none().h(px(LIST_FOOTER_HEIGHT)))
                                .into_any_element()
                        } else {
                            list(self.list_state.clone(), cx.processor(Self::render_message))
                                .size_full()
                                .into_any_element()
                        })
                        .when(list_ring, |container| {
                            container
                                .child(div().absolute().inset_0().border_2().border_color(primary))
                        })
                        .into_any_element()
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .min_w_0()
            .on_key_down(cx.listener(|pane, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && pane.channel_search.read(cx).is_expanded() {
                    pane.channel_search
                        .update(cx, |search, cx| search.reset(window, cx));
                }
            }))
            .when_some(dm_header, |view, header| view.child(header))
            .when_some(voice_chat_header, |view, header| view.child(header))
            .children(thread_panel_header)
            .when(!is_dm_view && !is_voice_chat && !self.in_thread_panel, |view| {
                view.child(
                paper(PaperProps {
            elevation: crate::components::paper::embossed(5, 0),
            ..paper::default_props()
        }, cx)
                    .shadow_none()
                    .border_l_0()
                    .border_r_0()
                    .border_t_0()
                    .when(mutualzz_ui::has_wallpaper(), |header| {
                        header
                            .bg(gpui::transparent_black())
                            .border_color(with_alpha(cx.theme().colors.surface.solid(), HEADER_DIVIDER_ALPHA))
                    })
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .p(theme_spacing(2.5))
                    .h_full()
                    .max_h(px(HEADER_MAX_HEIGHT))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .flex_1()
                            .gap(theme_spacing(2.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme_spacing(1.0))
                                    .min_w_0()
                                    .children(thread_parent_link)
                                    .children(channel_icon_or_glyph(
                                        header_custom_icon.as_ref(),
                                        Some(match thread_kind {
                                            Some((true, _)) => {
                                                Icon::new(IconName::LockKey).weight(Weight::Fill)
                                            }
                                            Some((false, _)) if is_forum_post_header => {
                                                Icon::new(IconName::ChatTeardropText)
                                                    .weight(Weight::Fill)
                                            }
                                            Some((false, _)) => Icon::new(IconName::ChatsCircle)
                                                .weight(Weight::Fill),
                                            None if is_direct_message => {
                                                Icon::new(IconName::Users)
                                            }
                                            None if is_forum => Icon::new(IconName::ChatsTeardrop)
                                                .weight(Weight::Fill),
                                            None => Icon::new(IconName::Hash),
                                        }),
                                        HEADER_ICON_SIZE,
                                    ))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .typography(TypographyLevel::LabelSm)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(header_name_element),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_1()
                                    .items_center()
                                    .min_w_0()
                                    .when_some(topic_element, |topic_row, topic| {
                                        topic_row
                                            .child(
                                                divider(
                                                    DividerProps {
                                                        orientation: DividerOrientation::Vertical,
                                                        ..DividerProps::default()
                                                    },
                                                    cx,
                                                )
                                                .mx(theme_spacing(TOPIC_DIVIDER_MARGIN)),
                                            )
                                            .child(div().flex_1().min_w_0().child(topic))
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(1.25))
                            .children(threads_trigger)
                            .children(pins_trigger)
                            .child(
                                Tooltip::new(
                                    "toggle-members-tooltip",
                                    TooltipProps {
                                        placement: TooltipPlacement::Bottom,
                                        ..crate::components::tooltip::props(if member_list_visible {
                                            t("chat:header.memberList.hide")
                                        } else {
                                            t("chat:header.memberList.show")
                                        })
                                    },
                                )
                                .child(
                                    IconButton::new(
                                        "toggle-members",
                                        Icon::new(IconName::Users).weight(Weight::Fill),
                                        IconButtonProps {
                                            color: if member_list_visible {
                                                ButtonColor::from(Color::Success)
                                            } else {
                                                icon_button::default_props(cx).color
                                            },
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |pane, _event, _window, cx| {
                                            pane.toggle_member_list(cx);
                                        },
                                    )),
                                ),
                            )
                            .children(search_panel),
                    ),
            )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .overflow_hidden()
                    .min_h_0()
                    .child(
                        paper(
                            PaperProps {
                                surface_role: mutualzz_ui::has_wallpaper().then_some(
                                    SurfaceRole::Wallpaper(mutualzz_ui_core::WallpaperSurfaceRole::Content),
                                ),
                                ..paper::default_props()
                            },
                            cx,
                        )
                            .border_l_0()
                            .border_r_0()
                            .border_b_0()
                            .rounded_none()
                            .when(self.in_thread_panel, |pane| {
                                pane.border_t_0().bg(transparent_black()).shadow_none()
                            })
                            .when(mutualzz_ui::has_wallpaper() && !self.in_thread_panel, |pane| {
                                pane.pl(theme_spacing(WALLPAPER_CONTENT_PADDING_LEFT))
                                    .pr(theme_spacing(WALLPAPER_CONTENT_PADDING_RIGHT))
                                    .pb(theme_spacing(WALLPAPER_CONTENT_PADDING_BOTTOM))
                            })
                            .flex_col()
                            .flex_1()
                            .relative()
                            .overflow_hidden()
                            .min_h_0()
                            .min_w_0()
                            .group(CHANNEL_DROP_GROUP)
                            .on_drop(cx.listener(|pane, paths: &gpui::ExternalPaths, _window, cx| {
                                pane.add_files(paths.paths().to_vec(), cx);
                            }))
                            .child(div().flex_1().overflow_hidden().min_h_0().when(!is_forum, |body| body.py_2()).child(body))
                            .when(can_drop_files, |pane| {
                                pane.child(
                                    deferred(crate::components::file_drop_zone::file_drop_overlay(
                                        CHANNEL_DROP_GROUP,
                                        cx,
                                    ))
                                    .with_priority(1),
                                )
                            })
                            .children(thread_notice.map(|notice| {
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(text_colors.muted)
                                    .px(theme_spacing(2.5))
                                    .pb(theme_spacing(1.0))
                                    .child(notice)
                            }))
                            .child(
                                div()
                                    .key_context(COMPOSER_KEY_CONTEXT)
                                    .on_action(cx.listener(Self::send_message))
                                    .on_action(cx.listener(Self::cancel_reply))
                                    .on_action(cx.listener(Self::attach_files))
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .when(thread_locked_out || is_forum, |composer| composer.hidden())
                                    .when_some(slowmode_shake, |composer, offset| {
                                        composer.translate(px(offset), px(0.0))
                                    })
                                    .when(!mutualzz_ui::has_wallpaper(), |composer| {
                                        composer
                                            .ml(theme_spacing(1.25))
                                            .mr(theme_spacing(1.75))
                                            .mb(theme_spacing(3.5))
                                    })
                                    .children(self.send_error.clone().map(|error| {
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(colors.danger)
                                            .child(error)
                                    }))
                                    .when(typing_indicator.is_some() || slowmode_notice.is_some() || timeout_notice.is_some() || rules_notice.is_some() || email_notice || preview_notice.is_some(), |composer| {
                                        composer.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(theme_spacing(2.0))
                                                .px(theme_spacing(1.25))
                                                .py(theme_spacing(1.0))
                                                .children(typing_indicator)
                                                .children(timeout_notice.map(|notice| {
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .flex_none()
                                                        .items_center()
                                                        .gap(theme_spacing(0.75))
                                                        .ml_auto()
                                                        .child(
                                                            Icon::new(IconName::Timer)
                                                                .weight(Weight::Fill)
                                                                .size(px(SLOWMODE_ICON_SIZE))
                                                                .color(colors.danger),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(chat_text_size(cx)))
                                                                .text_color(text_colors.secondary)
                                                                .child(notice),
                                                        )
                                                }))
                                                .children(rules_notice)
                                                .children(email_notice.then(|| self.email_verification_notice(cx)))
                                                .children(preview_notice)
                                                .children(slowmode_notice.map(|notice| {
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .flex_none()
                                                        .items_center()
                                                        .gap(theme_spacing(0.75))
                                                        .ml_auto()
                                                        .child(
                                                            Icon::new(IconName::Clock)
                                                                .size(px(SLOWMODE_ICON_SIZE))
                                                                .color(text_colors.secondary),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(chat_text_size(cx)))
                                                                .text_color(text_colors.secondary)
                                                                .child(notice),
                                                        )
                                                })),
                                        )
                                    })
                                    .children(has_upload_tray.then(|| self.render_upload_tray(cx)))
                                    .when(scheduled_here > 0 && self.editing_message_id.is_none(), |composer| {
                                        composer.child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(text_colors.muted)
                                                .px(theme_spacing(2.0))
                                                .pb(theme_spacing(0.75))
                                                .child(t_count(
                                                    "chat:scheduledMessages.channelNotice",
                                                    scheduled_here as i64,
                                                    &[],
                                                )),
                                        )
                                    })
                                    .when_some(replying_to_label, |composer, label| {
                                        composer.child(
                                            paper(
                                                composer_surface(mutualzz_ui_core::WallpaperSurfaceRole::Card),
                                                cx,
                                            )
                                            .flex_row()
                                            .items_center()
                                            .gap(theme_spacing(1.0))
                                            .px(theme_spacing(1.5))
                                            .py(theme_spacing(0.75))
                                            .when(!has_upload_tray, |banner| banner.rounded_t(px(COMPOSER_RADIUS)))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .typography(TypographyLevel::BodyXs)
                                                    .text_color(text_colors.secondary)
                                                    .child(label),
                                            )
                                            .when(replying_to_other, |banner| {
                                                banner.child(
                                                    div()
                                                        .id("reply-mention-toggle")
                                                        .flex_none()
                                                        .whitespace_nowrap()
                                                        .cursor_pointer()
                                                        .user_select_none()
                                                        .typography(TypographyLevel::BodyXs)
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(if reply_mention {
                                                            text_colors.accent
                                                        } else {
                                                            text_colors.secondary
                                                        })
                                                        .on_click(cx.listener(|pane, _event, _window, cx| {
                                                            pane.reply_mention = !pane.reply_mention;
                                                            cx.notify();
                                                        }))
                                                        .child(if reply_mention { t("chat:composer.mentionOn") } else { t("chat:composer.mentionOff") }),
                                                )
                                            })
                                            .child(
                                                IconButton::new(
                                                    "cancel-reply",
                                                    Icon::new(IconName::X),
                                                    IconButtonProps {
                                                        size: SizeValue::Size(Size::Sm),
                                                        ..icon_button::default_props(cx)
                                                    },
                                                ).aria_label(t("chat:edit.cancelReplyA11y"))
                                                .on_click(cx.listener(|pane, _event, _window, cx| {
                                                    pane.replying_to_id = None;
                                                    cx.notify();
                                                })),
                                            ),
                                        )
                                    })
                                    .children(schedule_banner.map(|time| {
                                        self.render_schedule_banner(
                                            time,
                                            has_upload_tray || self.replying_to_id.is_some(),
                                            cx,
                                        )
                                    }))
                                    .child(
                                        paper(
                                            composer_surface(mutualzz_ui_core::WallpaperSurfaceRole::Composer),
                                            cx,
                                        )
                                        .p(theme_spacing(1.75))
                                        .when(self.composer_denial.is_none(), |input| {
                                            input.focus_on_mouse_down(
                                                self.composer_input.read(cx).focus_handle(cx),
                                            )
                                        })
                                        .rounded_b(px(COMPOSER_RADIUS))
                                        .when(!has_banner && !has_upload_tray, |input| {
                                            input.rounded_t(px(COMPOSER_RADIUS))
                                        })
                                        .flex_col()
                                        .when(!self.pending_stickers.is_empty(), |input| {
                                            input.child(self.render_sticker_tray(cx))
                                        })
                                        .child(
                                            div()
                                                .relative()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .w_full()
                                                .when(self.composer_denial.is_none(), |row| {
                                                    row.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .mr(theme_spacing(2.5))
                                                            .child(crate::components::trigger_bounds::track_trigger_bounds(
                                                                &self.plus_trigger_bounds,
                                                                    IconButton::new(
                                                                        "composer-plus",
                                                                        Icon::new(IconName::Plus),
                                                                        IconButtonProps {
                                                                            shape: ShapeValue::Shape(
                                                                                Shape::Rounded,
                                                                            ),
                                                                            ..icon_button::default_props(cx)
                                                                        },
                                                                    )
                                                                    .on_click(cx.listener(
                                                                        |pane, _event: &gpui::ClickEvent, window, cx| {
                                                                            let Some(trigger) = pane.plus_trigger_bounds.get() else {
                                                                                return;
                                                                            };
                                                                            pane.open_plus_menu(
                                                                                gpui::point(
                                                                                    trigger.left(),
                                                                                    trigger.top() - px(PLUS_MENU_OFFSET),
                                                                                ),
                                                                                window,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    )),
                                                            )),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .p(px(EDITOR_PADDING))
                                                        .text_size(px(chat_text_size(cx)))
                                                        .when(self.composer_denial.is_some(), |field| {
                                                            field
                                                                .relative()
                                                                .opacity(DENIED_COMPOSER_OPACITY)
                                                                .child(
                                                                    div()
                                                                        .id("composer-denied")
                                                                        .absolute()
                                                                        .inset_0()
                                                                        .cursor(gpui::CursorStyle::OperationNotAllowed)
                                                                        .occlude(),
                                                                )
                                                        })
                                                        .child(self.composer_input.clone()),
                                                )
                                                .when(self.composer_denial.is_none(), |row| {
                                                    row.child(self.render_expression_trigger(cx))
                                                }),
                                        ),
                                    ),
                            ),
                    )
                    .when_some(
                        member_list_data
                            .filter(|_| !showing_search_results && thread_side_panel.is_none()),
                        |row, data| row.child(MemberList { data }),
                    )
                    .when_some(
                        thread_side_panel.filter(|_| !showing_search_results),
                        |row, thread_pane| {
                            row.child(
                                paper(
                                    PaperProps {
                                        surface_role: Some(SurfaceRole::Wallpaper(
                                            mutualzz_ui_core::WallpaperSurfaceRole::Chrome,
                                        )),
                                        ..paper::default_props()
                                    },
                                    cx,
                                )
                                .border_t_0()
                                .border_r_0()
                                .border_b_0()
                                .relative()
                                .flex_col()
                                .flex_none()
                                .w(px(thread_panel_width))
                                .max_w(gpui::relative(THREAD_PANEL_MAX_WIDTH_FRACTION))
                                .overflow_hidden()
                                .min_h_0()
                                .child(thread_pane)
                                .children(thread_resize_bar),
                            )
                        },
                    )
                    .children(dm_member_list)
                    .children(search_results),
            )
            .child(self.context_menu.clone())
            .child(self.hover_toolbar.clone())
            .children(self.composer_mentions.clone())
            .children(self.composer_channels.clone())
            .child(self.composer_emojis.clone())
            .when(self.editing_message_id.is_some(), |pane| {
                pane.child(self.edit_emojis.clone())
            })
            .children(
                self.editing_message_id
                    .is_some()
                    .then(|| self.edit_mentions.clone())
                    .flatten(),
            )
            .children(
                self.editing_message_id
                    .is_some()
                    .then(|| self.edit_channels.clone())
                    .flatten(),
            )
            .when_some(
                self.emoji_picker
                    .as_ref()
                    .map(|open| (open.position, open.picker.clone())),
                |pane_root, (position, picker)| {
                    pane_root.child(
                        deferred(
                            anchored().position(position).child(
                                div()
                                    .relative()
                                    .on_mouse_down_out(cx.listener(|pane, _event, _window, cx| {
                                        pane.close_emoji_picker(cx);
                                    }))
                                    .child(picker)
                                    .child(mutualzz_ui::occluder()),
                            ),
                        )
                        .with_priority(EMOJI_PICKER_PRIORITY),
                    )
                },
            )
            .children(image_viewer_modal)
            .children(self.custom_reminder_element(window, cx))
            .children(self.email_verify_element(window, cx))
            .children(self.rules_modal_element())
            .children(self.schedule_picker_element(window, cx))
    }
}

fn member_list_visible_for_dm(
    chat_view: &WeakEntity<crate::routes::authenticated::ChatView>,
    cx: &App,
) -> bool {
    chat_view
        .upgrade()
        .is_some_and(|chat| chat.read(cx).member_list_visible(cx))
}

#[derive(Clone, PartialEq, Eq)]
enum PickerTarget {
    Reaction(String),
    Composer,
}

struct OpenEmojiPicker {
    target: PickerTarget,
    position: gpui::Point<gpui::Pixels>,
    picker: Entity<EmojiPicker>,
    _subscription: gpui::Subscription,
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, TimeZone};

    use super::typing_indicator::{TypingSegment, typing_segments};
    use super::{calendar_time, date_separator_label, is_same_local_day};

    #[test]
    fn date_separator_uses_electron_labels() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
        let noon = |day: u32| {
            chrono::Local
                .with_ymd_and_hms(2026, 11, day, 12, 0, 0)
                .unwrap()
                .to_rfc3339()
        };
        assert_eq!(
            date_separator_label(&noon(17), today).as_deref(),
            Some("Today")
        );
        assert_eq!(
            date_separator_label(&noon(16), today).as_deref(),
            Some("Yesterday")
        );
        assert_eq!(
            date_separator_label(&noon(3), today).as_deref(),
            Some("November 3, 2026")
        );
        assert_eq!(date_separator_label("invalid", today), None);
    }

    #[test]
    fn local_days_compare_in_local_time() {
        let morning = chrono::Local
            .with_ymd_and_hms(2026, 11, 17, 0, 30, 0)
            .unwrap();
        let evening = chrono::Local
            .with_ymd_and_hms(2026, 11, 17, 23, 30, 0)
            .unwrap();
        assert!(is_same_local_day(
            &morning.to_rfc3339(),
            &evening.to_rfc3339()
        ));
    }

    #[test]
    fn typing_text_matches_electron_strings() {
        let names = ["ann", "bo", "cy"];
        let custom_texts = ["cooking", "drawing"];
        let render_with = |count: usize, has_custom: &[bool]| {
            typing_segments(count, has_custom).map(|segments| {
                segments
                    .into_iter()
                    .map(|segment| match segment {
                        TypingSegment::Name(index) => names[index].to_owned(),
                        TypingSegment::CustomText(index) => custom_texts[index].to_owned(),
                        TypingSegment::Text(text) => text,
                    })
                    .collect::<String>()
            })
        };
        let render = |count: usize| render_with(count, &[]);
        assert_eq!(render(0), None);
        assert_eq!(render(1).as_deref(), Some("ann is typing…"));
        assert_eq!(render(2).as_deref(), Some("ann and bo are typing…"));
        assert_eq!(
            render(3).as_deref(),
            Some("ann, bo, and others are typing…")
        );
        assert_eq!(render_with(1, &[true]).as_deref(), Some("ann is cooking…"));
        assert_eq!(
            render_with(2, &[false, true]).as_deref(),
            Some("ann is typing, bo is drawing…")
        );
        assert_eq!(
            render_with(2, &[true, true]).as_deref(),
            Some("ann is cooking, bo is drawing…")
        );
        assert_eq!(
            render_with(3, &[true, true]).as_deref(),
            Some("ann, bo, and others are typing…")
        );
    }

    #[test]
    fn header_time_follows_dayjs_calendar_strings() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
        let at = |day: u32| {
            chrono::Local
                .with_ymd_and_hms(2026, 11, day, 15, 4, 0)
                .unwrap()
        };
        assert_eq!(calendar_time(at(17), today), "Today at 3:04 PM");
        assert_eq!(calendar_time(at(16), today), "Yesterday at 3:04 PM");
        assert_eq!(calendar_time(at(13), today), "Last Friday at 3:04 PM");
        assert_eq!(calendar_time(at(2), today), "11/02/2026 3:04 PM");
    }
}
