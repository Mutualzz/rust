use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::member_list::SpaceMemberWindow;
use crate::preferences::{MessagePreferences, NotificationPreferences, PrivacyPreferences};
use anyhow::Result;
use mutualzz_protocol::{
    Channel, ChannelDeletePayload, ChannelType, MemberListWindowItem, MemberListWindowOperation,
    MemberListWindowPayload, MessageAckPayload, MessageMention, PresencePayload,
    PresenceUpdatePayload, READ_STATE_TYPE_MESSAGES, RELATIONSHIP_FRIEND,
    RELATIONSHIP_INCOMING_REQUEST, RELATIONSHIP_OUTGOING_REQUEST, ReadyPayload, Relationship,
    RelationshipDeletePayload, Role, Space, SpaceNotificationSettings, TypingStartPayload, User,
    UserSettings,
};
use mutualzz_protocol::{
    Expression, ExpressionDeletePayload, MemberRoleChange, ReactionEmoji, SpaceMember,
};
use serde::Deserialize;

use crate::GatewayEvent;

#[derive(Deserialize)]
struct SpaceIdPayload {
    id: String,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BulkAckPayload {
    channel_id: String,
    last_message_id: String,
    #[serde(default)]
    last_acked_id: Option<String>,
    #[serde(default)]
    mention_count: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpaceMemberRemovePayload {
    space_id: String,
    user_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRemovalNotice {
    pub space_name: String,
    pub banned: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RoleDeletePayload {
    id: String,
    space_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessageReference {
    id: String,
    channel_id: String,
    author_id: Option<String>,
    author: Option<User>,
    content: Option<String>,
    #[serde(default)]
    mentions: Vec<MessageMention>,
}

const DO_NOT_DISTURB_STATUS: &str = "dnd";
const TYPING_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct MessageNotification {
    pub channel_id: String,
    pub message_id: String,
    pub author: Option<User>,
    pub content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadState {
    pub last_acked_id: Option<String>,
    pub mention_count: u32,
    pub flags: u64,
    pub notification_level: Option<u8>,
    pub muted_until: Option<String>,
}

pub const NOTIFICATION_LEVEL_ALL: u8 = 0;
pub const NOTIFICATION_LEVEL_MENTIONS: u8 = 1;
pub const NOTIFICATION_LEVEL_NOTHING: u8 = 2;
pub const DEFAULT_NOTIFICATION_LEVEL: u8 = NOTIFICATION_LEVEL_MENTIONS;
const READ_STATE_FLAG_MUTED: u64 = 1;

pub fn is_notification_mute_active(
    muted_until: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    muted_until
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
        .is_some_and(|until| until.with_timezone(&chrono::Utc) > now)
}

pub fn resolve_effective_notification_level(
    space: Option<&SpaceNotificationSettings>,
    space_default_level: Option<u8>,
    read_state: Option<&ReadState>,
    now: chrono::DateTime<chrono::Utc>,
) -> u8 {
    if is_notification_mute_active(
        read_state.and_then(|state| state.muted_until.as_deref()),
        now,
    ) {
        return NOTIFICATION_LEVEL_NOTHING;
    }
    if let Some(level) = read_state.and_then(|state| state.notification_level) {
        return level;
    }
    if is_notification_mute_active(space.and_then(|space| space.muted_until.as_deref()), now) {
        return NOTIFICATION_LEVEL_NOTHING;
    }
    space
        .and_then(|space| space.level)
        .or(space_default_level)
        .unwrap_or(DEFAULT_NOTIFICATION_LEVEL)
}

impl ReadState {
    pub fn is_channel_notification_muted(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        is_notification_mute_active(self.muted_until.as_deref(), now)
            || self.notification_level == Some(NOTIFICATION_LEVEL_NOTHING)
    }

    pub fn is_muted(&self) -> bool {
        self.flags & READ_STATE_FLAG_MUTED != 0
    }

    fn apply_payload(&mut self, payload: &mutualzz_protocol::ReadStatePayload) {
        self.flags = payload.flags;
        self.notification_level = payload.notification_level;
        self.muted_until = payload.muted_until.clone();
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnreadSummary {
    pub is_unread: bool,
    pub mention_count: u32,
    pub display_mention_count: u32,
    pub notification_muted: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessageIdPayload {
    message_id: String,
}

#[derive(serde::Deserialize)]
struct IdPayload {
    id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationReadPayload {
    ids: Vec<String>,
    read_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecipientChangePayload {
    channel_id: String,
    user_id: String,
    #[serde(default)]
    user: Option<User>,
}

#[derive(Debug, Clone)]
pub struct KnownSpaceMember {
    pub user_id: String,
    pub nickname: Option<String>,
    pub user: Option<User>,
    pub role_ids: Vec<String>,
    pub equipped_cosmetics: Option<mutualzz_protocol::EquippedCosmetics>,
}

impl KnownSpaceMember {
    pub fn display_name(&self) -> String {
        self.nickname
            .clone()
            .or_else(|| {
                self.user
                    .as_ref()
                    .map(|user| user.display_name().to_owned())
            })
            .unwrap_or_default()
    }

    pub fn username(&self) -> Option<&str> {
        self.user.as_ref().map(|user| user.username.as_str())
    }
}

use crate::onboarding::OnboardingStep;

#[derive(Default)]
pub struct ClientState {
    pub presence_schedule: Option<crate::custom_status::PresenceSchedule>,
    pending_custom_status_schedule: Option<Option<crate::custom_status::CustomStatusSchedule>>,
    pending_own_custom_activity: Option<Option<crate::presence::PresenceActivity>>,
    presence_schedule_changed: bool,
    pub(crate) gateway_session_id: Option<String>,
    pub current_user: Option<User>,
    pub spaces: Vec<Space>,
    pub channels: HashMap<String, Channel>,
    forum_first_messages: HashMap<String, crate::messages::ChannelMessages>,
    slowmode_ends_at: HashMap<String, Instant>,
    pub read_states: HashMap<String, ReadState>,
    pub presences: HashMap<String, PresencePayload>,
    pub current_theme_id: Option<String>,
    pub prefer_embossed: bool,
    pub current_icon: Option<String>,
    onboarding_step: Option<OnboardingStep>,
    last_seen_changelog_id: Option<String>,
    pub reduced_motion: bool,
    pub cosmetic_animation: crate::cosmetics::CosmeticAnimationMode,
    pub high_contrast: bool,
    pub default_member_list_visible: bool,
    pub ui_density: Option<String>,
    pub voice_preferences: crate::voice::VoicePreferences,
    pub message_preferences: MessagePreferences,
    pub notification_preferences: NotificationPreferences,
    pub privacy_preferences: PrivacyPreferences,
    pub nsfw_enabled: bool,
    pub show_tour: bool,
    pub profile_editor_tour_seen: bool,
    pub age_verification_pending: bool,
    pub age_verification_checking: bool,
    pub space_positions: Vec<String>,
    pub member_list_windows: HashMap<String, SpaceMemberWindow>,
    pub searched_members: HashMap<String, HashMap<String, mutualzz_protocol::SpaceMemberPayload>>,
    pub member_access: crate::member_access::MemberAccess,
    pub relationships: Vec<Relationship>,
    pub users: HashMap<String, User>,
    pub expressions: Vec<Expression>,
    pending_notifications: Vec<MessageNotification>,
    pub inbox: crate::inbox::Inbox,
    pub bridge_chat: crate::bridges::BridgeChat,
    pub voice_states: crate::voice::VoiceStates,
    pub calls: crate::voice::Calls,
    pub call_stage: crate::voice::CallStage,
    pub(crate) pending_call_effects: Vec<crate::voice::CallEffect>,
    pub voice: crate::voice::VoiceConnection,
    pub(crate) pending_voice_effects: Vec<crate::voice::VoiceEffect>,
    pub channel_last_messages: HashMap<String, mutualzz_protocol::Message>,
    pub last_mention_messages: HashMap<String, mutualzz_protocol::Message>,
    pub mention_inbox: crate::inbox_mentions::MentionsCache,
    pub space_notification_settings: HashMap<String, SpaceNotificationSettings>,
    pub space_channel_follows: HashMap<String, mutualzz_protocol::SpaceChannelFollows>,
    pub space_invites: HashMap<String, Vec<crate::Invite>>,
    pub custom_themes: Vec<mutualzz_protocol::ApiTheme>,
    pub saved_theme_ids: Vec<String>,
    pub space_bans: HashMap<String, Vec<mutualzz_protocol::SpaceBan>>,
    pending_inbox_alerts: Vec<crate::inbox::InboxAlert>,
    pending_space_removals: Vec<SpaceRemovalNotice>,
    pending_user_fetches: Vec<String>,
    typing: HashMap<String, Vec<(String, Instant)>>,
    created_space_id: Option<String>,
}

impl ClientState {
    fn apply_bridge_event(&mut self, name: &str, data: &serde_json::Value) -> Result<()> {
        use crate::bridges::BridgeChatEvent;
        match BridgeChatEvent::parse(name, data)? {
            Some(BridgeChatEvent::Entry(entry)) => self.bridge_chat.add(*entry),
            Some(BridgeChatEvent::Presence { bridge_id, players }) => {
                self.bridge_chat.set_players(&bridge_id, players)
            }
            Some(BridgeChatEvent::Removed { bridge_id }) => self.bridge_chat.clear(&bridge_id),
            Some(BridgeChatEvent::Acked {
                bridge_id,
                last_acked_id,
            }) => self
                .bridge_chat
                .apply_remote_ack(&bridge_id, &last_acked_id),
            None => {}
        }
        Ok(())
    }

    pub fn apply(&mut self, event: GatewayEvent) -> Result<()> {
        let GatewayEvent::Dispatch { name, data, .. } = event else {
            return Ok(());
        };
        if name.starts_with("MESSAGE_") && self.is_forum_first_message_event(&name, &data) {
            match crate::messages::MessageEvent::parse(&name, &data) {
                Ok(Some(message_event)) => self.apply_forum_first_message_event(message_event),
                Ok(None) => {}
                Err(error) => eprintln!("failed to parse {name} for a forum topic: {error:#}"),
            }
        }
        match name.as_str() {
            "READY" => {
                self.apply_ready(serde_json::from_value(data)?);
                self.voice_gateway_reconnected();
            }
            "RESUME" => {
                if let Some(calls) = data.get("calls").filter(|calls| !calls.is_null()) {
                    let effects = self.calls.hydrate(serde_json::from_value(calls.clone())?);
                    self.apply_call_effects(effects);
                }
                if let Some(states) = data.get("voiceStates").filter(|states| states.is_array()) {
                    self.voice_states
                        .replace(serde_json::from_value(states.clone())?);
                }
                self.voice_gateway_reconnected();
            }
            "VOICE_SERVER_UPDATE" => self.on_voice_server_update(serde_json::from_value(data)?),
            "VOICE_STATE_UPDATE" => {
                let state: mutualzz_protocol::VoiceState = serde_json::from_value(data.clone())?;
                let join_error = self.voice_join_error(&state, &data);
                if let Some(transition) = self.voice_states.apply_update(state.clone()) {
                    self.sync_self_from_voice_state(&state);
                    self.on_own_voice_state_update(&state, join_error);
                    self.play_remote_voice_member_sound(&transition);
                    if transition.channel_id.is_none() {
                        self.voice.video.forget_user(&transition.user_id);
                    }
                }
            }
            "VOICE_STATE_SYNC" => {
                let payload: mutualzz_protocol::VoiceStateSyncPayload =
                    serde_json::from_value(data)?;
                for state in &payload.states {
                    self.sync_self_from_voice_state(state);
                }
                self.voice_states.apply_sync(payload);
            }
            "CALL_CREATE" => {
                let self_id = self.current_user.as_ref().map(|user| user.id.clone());
                let call: mutualzz_protocol::ApiCall = serde_json::from_value(data)?;
                let channel_id = call.channel_id.clone();
                let effects = self.calls.on_call_create(call, self_id.as_deref());
                self.apply_call_effects(effects);
                if !self.channels.contains_key(&channel_id) {
                    self.pending_call_effects
                        .push(crate::voice::CallEffect::ResolveChannel { channel_id });
                }
            }
            "CALL_UPDATE" => {
                let self_id = self.current_user.as_ref().map(|user| user.id.clone());
                let effects = self.calls.on_call_update(
                    serde_json::from_value(data)?,
                    self_id.as_deref(),
                    self.voice
                        .joining_channel_id()
                        .map(str::to_owned)
                        .as_deref(),
                );
                self.apply_call_effects(effects);
            }
            "CALL_DELETE" => {
                let self_id = self.current_user.as_ref().map(|user| user.id.clone());
                let effects = self
                    .calls
                    .on_call_delete(serde_json::from_value(data)?, self_id.as_deref());
                self.apply_call_effects(effects);
            }
            "PRESENCE_SCHEDULE_UPDATE" => {
                if self.is_own_user(data.get("userId")) {
                    self.presence_schedule = data
                        .get("schedule")
                        .and_then(|schedule| serde_json::from_value(schedule.clone()).ok());
                    self.presence_schedule_changed = true;
                }
            }
            "CUSTOM_STATUS_SCHEDULE_UPDATE" => {
                if self.is_own_user(data.get("userId")) {
                    self.pending_custom_status_schedule = Some(
                        data.get("schedule")
                            .and_then(|schedule| serde_json::from_value(schedule.clone()).ok()),
                    );
                }
            }
            "USER_SETTINGS_UPDATE" => self.apply_settings(serde_json::from_value(data)?),
            "THEME_UPDATE" => self.add_custom_theme(serde_json::from_value(data)?),
            "USER_UPDATE" => {
                let has_email = data.get("email").is_some();
                self.apply_user_update(serde_json::from_value(data)?, has_email);
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                if let Some(last_message) = data
                    .get("lastMessage")
                    .filter(|value| !value.is_null())
                    .and_then(|value| {
                        serde_json::from_value::<mutualzz_protocol::Message>(value.clone()).ok()
                    })
                {
                    self.update_last_message(last_message);
                }
                self.upsert_channel(serde_json::from_value(data)?)
            }
            "CHANNEL_RECIPIENT_ADD" => {
                let payload: RecipientChangePayload = serde_json::from_value(data)?;
                self.add_channel_recipient(payload);
            }
            "CHANNEL_RECIPIENT_REMOVE" => {
                let payload: RecipientChangePayload = serde_json::from_value(data)?;
                self.remove_channel_recipient(&payload.channel_id, &payload.user_id);
            }
            "CHANNEL_UPDATE_BULK" => {
                let channels: Vec<Channel> = serde_json::from_value(data)?;
                for channel in channels {
                    self.upsert_channel(channel);
                }
            }
            "CHANNEL_DELETE_BULK" => {
                let payloads: Vec<ChannelDeletePayload> = serde_json::from_value(data)?;
                for payload in payloads {
                    self.remove_threads_of_parent(&payload.id);
                    self.channels.remove(&payload.id);
                }
            }
            "THREAD_CREATE" | "THREAD_UPDATE" => {
                let thread: Channel = serde_json::from_value(data)?;
                if !self.channels.contains_key(&thread.id) && thread.thread_archived() {
                    return Ok(());
                }
                self.upsert_channel(thread);
            }
            "THREAD_DELETE" => {
                let payload: ChannelDeletePayload = serde_json::from_value(data)?;
                self.remove_thread(&payload.id);
            }
            "THREAD_MEMBERS_UPDATE" => {
                let payload: mutualzz_protocol::ThreadMembersUpdatePayload =
                    serde_json::from_value(data)?;
                self.apply_thread_members_update(payload);
            }
            "MESSAGE_ACK_BULK" => {
                let acks: Vec<Option<BulkAckPayload>> = serde_json::from_value(data)?;
                for ack in acks.into_iter().flatten() {
                    let read_state = self.read_states.entry(ack.channel_id).or_default();
                    read_state.last_acked_id =
                        Some(ack.last_acked_id.unwrap_or(ack.last_message_id));
                    read_state.mention_count = ack.mention_count;
                }
            }
            "MESSAGE_DELETE_BULK" => {
                let payloads: Vec<mutualzz_protocol::MessageDeletePayload> =
                    serde_json::from_value(data)?;
                for payload in payloads {
                    self.mention_inbox.remove(&payload.id);
                }
            }
            "SPACE_MEMBER_ADD" => {
                let member: mutualzz_protocol::SpaceMemberPayload = serde_json::from_value(data)?;
                if member.user.is_some() {
                    let space_id = member.space_id.clone();
                    self.receive_space_members(&space_id, vec![member]);
                }
            }
            "SPACE_MEMBER_REMOVE" => {
                let payload: SpaceMemberRemovePayload = serde_json::from_value(data)?;
                self.remove_space_member(&payload.space_id, &payload.user_id);
            }
            "CHANNEL_DELETE" => {
                let payload: ChannelDeletePayload = serde_json::from_value(data)?;
                self.remove_threads_of_parent(&payload.id);
                self.channels.remove(&payload.id);
            }
            "MESSAGE_CREATE" => {
                let full_message =
                    serde_json::from_value::<mutualzz_protocol::Message>(data.clone()).ok();
                if let Some(message) = full_message.clone() {
                    let is_blocked = message
                        .author_id
                        .as_deref()
                        .is_some_and(|author_id| self.i_blocked(author_id));
                    if !is_blocked {
                        self.insert_inbox_mention(&message);
                    }
                    self.note_thread_message(&message);
                    self.update_last_message(message);
                }
                if self.note_new_message(serde_json::from_value(data)?)
                    && let Some(message) = full_message
                {
                    self.last_mention_messages
                        .insert(message.channel_id.clone(), message);
                }
            }
            "SPACE_CREATE" => self.add_space(serde_json::from_value(data)?),
            "SPACE_UPDATE" => self.update_space(serde_json::from_value(data)?),
            "INVITE_CREATE" => {
                let invite: crate::Invite = serde_json::from_value(data)?;
                if invite.channel_id.is_some() {
                    self.add_space_invite(invite);
                }
            }
            "INVITE_UPDATE" => {
                let invite: crate::Invite = serde_json::from_value(data)?;
                if invite.channel_id.is_some() {
                    self.update_space_invite(invite);
                }
            }
            "INVITE_DELETE" => {
                let payload: mutualzz_protocol::InviteDeletePayload = serde_json::from_value(data)?;
                if let Some(space_id) = payload.space_id {
                    self.remove_space_invite(&space_id, &payload.code);
                }
            }
            bridge_event if crate::bridges::is_bridge_dispatch(bridge_event) => {
                self.apply_bridge_event(bridge_event, &data)?
            }
            "SPACE_BAN_ADD" => self.add_space_ban(serde_json::from_value(data)?),
            "SPACE_BAN_REMOVE" => {
                let payload: mutualzz_protocol::SpaceBanRemovePayload =
                    serde_json::from_value(data)?;
                self.remove_space_ban(&payload.space_id, &payload.user_id);
            }
            "ROLE_CREATE" | "ROLE_UPDATE" => self.upsert_role(serde_json::from_value(data)?),
            "ROLE_DELETE" => {
                let payload: RoleDeletePayload = serde_json::from_value(data)?;
                self.remove_role(&payload.space_id, &payload.id);
            }
            "SPACE_DELETE" => {
                let payload: SpaceIdPayload = serde_json::from_value(data)?;
                let space_name = self
                    .spaces
                    .iter()
                    .find(|space| space.id == payload.id)
                    .map(|space| space.name.clone());
                if let Some(space_name) = space_name {
                    match payload.reason.as_deref() {
                        Some("banned") => self.pending_space_removals.push(SpaceRemovalNotice {
                            space_name,
                            banned: true,
                        }),
                        Some("kicked") => self.pending_space_removals.push(SpaceRemovalNotice {
                            space_name,
                            banned: false,
                        }),
                        _ => {}
                    }
                }
                self.remove_space(&payload.id);
            }
            "TYPING_START" => {
                let payload: TypingStartPayload = serde_json::from_value(data)?;
                self.started_typing(payload.channel_id, payload.user_id, Instant::now());
            }
            "MESSAGE_ACK" => self.apply_ack(serde_json::from_value(data)?),
            "READ_STATE_UPDATE" => self.merge_read_state(serde_json::from_value(data)?),
            "SPACE_CHANNEL_FOLLOWS_UPDATE" => {
                let follows: mutualzz_protocol::SpaceChannelFollows = serde_json::from_value(data)?;
                self.space_channel_follows
                    .insert(follows.space_id.clone(), follows);
            }
            "SPACE_NOTIFICATION_SETTINGS_UPDATE" => {
                let settings: SpaceNotificationSettings = serde_json::from_value(data)?;
                self.space_notification_settings
                    .insert(settings.space_id.clone(), settings);
            }
            "SPACE_MEMBER_LIST_UPDATE" => self.apply_member_list(serde_json::from_value(data)?),
            "PRESENCE_UPDATE" => self.apply_presence(serde_json::from_value(data)?),
            "RELATIONSHIP_CREATE" => self.add_relationship(serde_json::from_value(data)?),
            "RELATIONSHIP_UPDATE" => self.update_relationship(serde_json::from_value(data)?),
            "RELATIONSHIP_DELETE" => self.remove_relationship(serde_json::from_value(data)?),
            "SPACE_MEMBER_UPDATE" => self.update_space_member(serde_json::from_value(data)?),
            "SPACE_MEMBER_ROLE_ADD" => {
                let change: MemberRoleChange = serde_json::from_value(data)?;
                self.change_member_role(change, true);
            }
            "SPACE_MEMBER_ROLE_REMOVE" => {
                let change: MemberRoleChange = serde_json::from_value(data)?;
                self.change_member_role(change, false);
            }
            "EXPRESSION_CREATE" => self.add_expression(serde_json::from_value(data)?),
            "EXPRESSION_UPDATE" => self.update_expression(serde_json::from_value(data)?),
            "VOICE_CHANNEL_EFFECT_SEND" => {
                self.on_voice_channel_effect_send(serde_json::from_value(data)?)
            }
            "MESSAGE_BOOKMARK_CREATE" => {
                let bookmark: mutualzz_protocol::MessageBookmark = serde_json::from_value(data)?;
                self.inbox.bookmarks.mark_added(&bookmark.message_id);
                self.pending_inbox_alerts
                    .push(crate::inbox::InboxAlert::BookmarksChanged);
            }
            "MENTION_DISMISS" => {
                let payload: MessageIdPayload = serde_json::from_value(data)?;
                self.mention_inbox.remove(&payload.message_id);
            }
            "MENTIONS_CLEARED" => self.mention_inbox.clear_all(),
            "MESSAGE_BOOKMARK_DELETE" => {
                let payload: MessageIdPayload = serde_json::from_value(data)?;
                self.inbox.bookmarks.mark_removed(&payload.message_id);
            }
            "MESSAGE_REMINDER_UPDATE" => {
                self.pending_inbox_alerts
                    .push(crate::inbox::InboxAlert::RemindersChanged);
                if self.inbox.reminders.upsert(serde_json::from_value(data)?) {
                    self.pending_inbox_alerts
                        .push(crate::inbox::InboxAlert::ReminderDue);
                }
            }
            "MESSAGE_REMINDER_DELETE" => {
                let payload: MessageIdPayload = serde_json::from_value(data)?;
                self.inbox.reminders.remove(&payload.message_id);
            }
            "SCHEDULED_MESSAGE_UPDATE" => {
                let scheduled: mutualzz_protocol::ScheduledMessage = serde_json::from_value(data)?;
                let reason = scheduled.failure_reason.clone().unwrap_or_default();
                if self.inbox.scheduled_messages.upsert(scheduled) {
                    self.pending_inbox_alerts
                        .push(crate::inbox::InboxAlert::ScheduledFailed(reason));
                }
            }
            "SCHEDULED_MESSAGE_DELETE" => {
                let payload: IdPayload = serde_json::from_value(data)?;
                self.inbox.scheduled_messages.remove(&payload.id);
            }
            "NOTIFICATION_CREATE" => {
                let notification: mutualzz_protocol::InboxNotification =
                    serde_json::from_value(data)?;
                self.inbox.notifications.handle_create(notification.clone());
                self.pending_inbox_alerts
                    .push(crate::inbox::InboxAlert::Notification(notification));
            }
            "NOTIFICATION_READ" => {
                let payload: NotificationReadPayload = serde_json::from_value(data)?;
                self.inbox
                    .notifications
                    .handle_read(&payload.ids, &payload.read_at);
            }
            "NOTIFICATION_DELETE" => {
                let payload: IdPayload = serde_json::from_value(data)?;
                self.inbox.notifications.handle_delete(&payload.id);
            }
            "EXPRESSION_DELETE" => {
                let payload: ExpressionDeletePayload = serde_json::from_value(data)?;
                match payload.space_id.as_deref() {
                    None => self
                        .expressions
                        .retain(|expression| expression.id != payload.id),
                    Some(space_id) => {
                        if let Some(expressions) = self
                            .spaces
                            .iter_mut()
                            .find(|space| space.id == space_id)
                            .and_then(|space| space.expressions.as_mut())
                        {
                            expressions.retain(|expression| expression.id != payload.id);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn apply_ready(&mut self, ready: ReadyPayload) {
        self.gateway_session_id = Some(ready.session_id.clone());
        self.presence_schedule = ready
            .presence_schedule
            .as_ref()
            .and_then(|schedule| serde_json::from_value(schedule.clone()).ok());
        self.presence_schedule_changed = true;
        self.pending_custom_status_schedule = Some(
            ready
                .custom_status_schedule
                .as_ref()
                .and_then(|schedule| serde_json::from_value(schedule.clone()).ok()),
        );
        self.spaces.clear();
        self.channels.clear();
        self.expressions.clear();
        self.custom_themes.clear();
        self.saved_theme_ids.clear();
        let call_effects = self.calls.hydrate(ready.calls.clone().unwrap_or_default());
        self.apply_call_effects(call_effects);
        if let Some(voice_states) = ready.voice_states.clone() {
            self.voice_states.replace(voice_states);
        }
        for theme in ready.themes.iter().cloned() {
            self.add_custom_theme(theme);
        }
        for theme in ready.saved_themes.iter().cloned() {
            self.add_saved_theme(theme);
        }
        for theme in ready.spaces.iter().filter_map(|space| space.theme.clone()) {
            self.add_custom_theme(theme);
        }
        for mut space in ready.spaces {
            for channel in space.channels.take().unwrap_or_default() {
                self.channels.insert(channel.id.clone(), channel);
            }
            self.touch_members_of(&space);
            self.spaces.push(space);
        }
        for channel in ready.channels {
            self.channels.insert(channel.id.clone(), channel);
        }
        for thread in ready.threads.unwrap_or_default() {
            self.channels.insert(thread.id.clone(), thread);
        }
        for expression in ready.expressions {
            self.add_expression(expression);
        }
        self.inbox
            .bookmarks
            .replace_all(ready.bookmarked_message_ids.unwrap_or_default());
        self.inbox
            .reminders
            .replace_all(ready.reminders.unwrap_or_default());
        self.inbox
            .scheduled_messages
            .replace_all(ready.scheduled_messages.unwrap_or_default());
        self.inbox
            .notifications
            .reset_from_ready(ready.unread_notification_count.unwrap_or(0));
        self.read_states = ready
            .read_states
            .unwrap_or_default()
            .into_iter()
            .filter(|read_state| read_state.state_type == READ_STATE_TYPE_MESSAGES)
            .map(|read_state| {
                let state = ReadState {
                    last_acked_id: read_state.last_acked_id,
                    mention_count: read_state.mention_count,
                    flags: read_state.flags,
                    notification_level: read_state.notification_level,
                    muted_until: read_state.muted_until,
                };
                (read_state.id, state)
            })
            .collect();
        self.space_notification_settings = ready
            .space_notification_settings
            .unwrap_or_default()
            .into_iter()
            .map(|settings| (settings.space_id.clone(), settings))
            .collect();
        self.space_channel_follows = ready
            .space_channel_follows
            .unwrap_or_default()
            .into_iter()
            .map(|follows| (follows.space_id.clone(), follows))
            .collect();
        self.presences = ready.merged_presences;
        self.relationships = ready.relationships;
        self.users = ready
            .users
            .into_iter()
            .chain(
                self.channels
                    .values()
                    .flat_map(|channel| channel.recipients.iter().flatten().cloned()),
            )
            .map(|user| (user.id.clone(), user))
            .collect();
        self.current_user = Some(ready.user);
        if let Some(settings) = ready.settings {
            self.space_positions = settings.space_positions.unwrap_or_default();
            self.current_theme_id = settings.current_theme.flatten();
            self.prefer_embossed = settings.prefer_embossed.unwrap_or_default();
            self.current_icon = settings.current_icon.flatten();
            self.onboarding_step = settings
                .onboarding_step
                .flatten()
                .as_deref()
                .and_then(OnboardingStep::parse);
            self.last_seen_changelog_id = settings.last_seen_changelog_id.flatten();
            self.reduced_motion = settings.reduced_motion.unwrap_or_default();
            self.cosmetic_animation = settings
                .cosmetic_animation
                .as_deref()
                .map(crate::cosmetics::CosmeticAnimationMode::parse)
                .unwrap_or_default();
            self.high_contrast = settings.high_contrast.unwrap_or_default();
            self.default_member_list_visible = settings.default_member_list_visible.unwrap_or(true);
            self.ui_density = settings.ui_density;
            self.voice_preferences = crate::voice::VoicePreferences {
                self_mute: settings.preferred_self_mute.unwrap_or(false),
                self_deaf: settings.preferred_self_deaf.unwrap_or(false),
            };
            self.message_preferences = MessagePreferences::default();
            self.message_preferences
                .apply(&settings.message_preferences);
            self.notification_preferences = NotificationPreferences::default();
            self.notification_preferences
                .apply(&settings.notification_preferences);
            self.privacy_preferences = PrivacyPreferences::default();
            self.privacy_preferences
                .apply(&settings.privacy_preferences);
            self.nsfw_enabled = settings.nsfw_enabled.unwrap_or(false);
            self.show_tour = settings.show_tour.unwrap_or(false);
            self.profile_editor_tour_seen = settings.profile_editor_tour_seen.unwrap_or(false);
        } else {
            self.space_positions.clear();
            self.current_theme_id = None;
            self.prefer_embossed = false;
        }
    }

    fn relationship_position(&self, user_id: &str, other_user_id: &str) -> Option<usize> {
        self.relationships.iter().position(|relationship| {
            (relationship.user_id == user_id && relationship.other_user_id == other_user_id)
                || (relationship.user_id == other_user_id && relationship.other_user_id == user_id)
        })
    }

    fn add_relationship(&mut self, relationship: Relationship) {
        if self
            .relationship_position(&relationship.user_id, &relationship.other_user_id)
            .is_none()
        {
            self.queue_relationship_user_fetch(&relationship);
            self.relationships.push(relationship);
        }
    }

    fn update_relationship(&mut self, relationship: Relationship) {
        self.queue_relationship_user_fetch(&relationship);
        match self.relationship_position(&relationship.user_id, &relationship.other_user_id) {
            Some(index) => self.relationships[index] = relationship,
            None => self.relationships.push(relationship),
        }
    }

    fn queue_relationship_user_fetch(&mut self, relationship: &Relationship) {
        let Some(other_user_id) = self.relationship_other_user_id(relationship) else {
            return;
        };
        if self.find_user(other_user_id).is_some()
            || self
                .pending_user_fetches
                .iter()
                .any(|user_id| user_id == other_user_id)
        {
            return;
        }
        let other_user_id = other_user_id.to_owned();
        self.pending_user_fetches.push(other_user_id);
    }

    fn remove_relationship(&mut self, payload: RelationshipDeletePayload) {
        if let Some(index) = self.relationship_position(&payload.user_id, &payload.other_user_id) {
            self.relationships.remove(index);
        }
    }

    pub fn relationship_other_user_id<'a>(
        &self,
        relationship: &'a Relationship,
    ) -> Option<&'a str> {
        let current_user_id = self.current_user.as_ref()?.id.as_str();
        if relationship.user_id == current_user_id {
            Some(relationship.other_user_id.as_str())
        } else if relationship.other_user_id == current_user_id {
            Some(relationship.user_id.as_str())
        } else {
            None
        }
    }

    pub fn block_direction(&self, user_id: &str) -> (bool, bool) {
        let Some(current_user_id) = self.current_user.as_ref().map(|user| user.id.as_str()) else {
            return (false, false);
        };
        let blocked = self.relationships.iter().find(|relationship| {
            relationship.relationship_type == mutualzz_protocol::RELATIONSHIP_BLOCKED
                && self.relationship_other_user_id(relationship) == Some(user_id)
        });
        match blocked {
            Some(relationship) => {
                let i_blocked = relationship.user_id == current_user_id;
                (i_blocked, !i_blocked)
            }
            None => (false, false),
        }
    }

    pub fn relationship_with(&self, user_id: &str) -> Option<&Relationship> {
        self.relationships
            .iter()
            .find(|relationship| self.relationship_other_user_id(relationship) == Some(user_id))
    }

    pub fn remove_channel(&mut self, channel_id: &str) {
        self.channels.remove(channel_id);
    }

    pub fn relationship_type_with(&self, user_id: &str) -> Option<u8> {
        self.relationships
            .iter()
            .find(|relationship| self.relationship_other_user_id(relationship) == Some(user_id))
            .map(|relationship| relationship.relationship_type)
    }

    pub fn upsert_relationship(&mut self, relationship: Relationship) {
        self.update_relationship(relationship);
    }

    pub fn relationship_user(&self, relationship: &Relationship) -> Option<&User> {
        self.users
            .get(self.relationship_other_user_id(relationship)?)
    }

    fn relationships_of_type(&self, relationship_type: u8) -> Vec<&Relationship> {
        self.relationships
            .iter()
            .filter(|relationship| relationship.relationship_type == relationship_type)
            .collect()
    }

    pub fn friends(&self) -> Vec<&Relationship> {
        self.relationships_of_type(RELATIONSHIP_FRIEND)
    }

    pub fn online_friends(&self) -> Vec<&Relationship> {
        self.friends()
            .into_iter()
            .filter(|relationship| {
                self.relationship_other_user_id(relationship)
                    .is_some_and(|friend_id| {
                        !matches!(
                            self.presence_status_for_user(friend_id),
                            "offline" | "invisible"
                        )
                    })
            })
            .collect()
    }

    pub fn incoming_requests(&self) -> Vec<&Relationship> {
        self.relationships_of_type(RELATIONSHIP_INCOMING_REQUEST)
    }

    pub fn outgoing_requests(&self) -> Vec<&Relationship> {
        self.relationships_of_type(RELATIONSHIP_OUTGOING_REQUEST)
    }

    pub fn direct_message_channel_with(&self, user_id: &str) -> Option<&Channel> {
        self.channels.values().find(|channel| {
            channel.channel_type == ChannelType::Dm
                && channel
                    .recipients
                    .iter()
                    .flatten()
                    .any(|recipient| recipient.id == user_id)
        })
    }

    pub fn known_space_members(&self, space_id: &str) -> Vec<KnownSpaceMember> {
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut known = Vec::new();
        for member in space.members.iter().flatten() {
            if seen.insert(member.user_id.clone()) {
                known.push(KnownSpaceMember {
                    user_id: member.user_id.clone(),
                    nickname: member.nickname.clone(),
                    user: self.users.get(&member.user_id).cloned(),
                    role_ids: member.role_ids(),
                    equipped_cosmetics: member.equipped_cosmetics.clone(),
                });
            }
        }
        for member in self
            .searched_members
            .get(space_id)
            .into_iter()
            .flat_map(|members| members.values())
        {
            if seen.insert(member.user_id.clone()) {
                known.push(KnownSpaceMember {
                    user_id: member.user_id.clone(),
                    nickname: member.nickname.clone(),
                    user: member
                        .user
                        .clone()
                        .or_else(|| self.users.get(&member.user_id).cloned()),
                    role_ids: member
                        .roles
                        .iter()
                        .flatten()
                        .map(|role| role.role_id.clone())
                        .collect(),
                    equipped_cosmetics: member.equipped_cosmetics.clone(),
                });
            }
        }
        for member in self
            .member_list_windows
            .get(space_id)
            .into_iter()
            .flat_map(|window| window.rows.iter().flatten())
            .filter_map(|row| match row {
                crate::MemberListRow::Member(member) => Some(member),
                crate::MemberListRow::Group(_) => None,
            })
        {
            if seen.insert(member.user_id.clone()) {
                known.push(KnownSpaceMember {
                    user_id: member.user_id.clone(),
                    nickname: member.nickname.clone(),
                    user: member
                        .user
                        .clone()
                        .or_else(|| self.users.get(&member.user_id).cloned()),
                    role_ids: member
                        .roles
                        .iter()
                        .flatten()
                        .map(|role| role.role_id.clone())
                        .collect(),
                    equipped_cosmetics: member.equipped_cosmetics.clone(),
                });
            }
        }
        known
    }

    pub fn known_space_member_users(&self, space_id: &str) -> Vec<(&User, Option<&str>)> {
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return Vec::new();
        };
        let members = space
            .members
            .iter()
            .flatten()
            .map(|member| (member.user_id.as_str(), member.nickname.as_deref()))
            .chain(
                self.searched_members
                    .get(space_id)
                    .into_iter()
                    .flat_map(|members| members.values())
                    .map(|member| (member.user_id.as_str(), member.nickname.as_deref())),
            )
            .chain(
                self.member_list_windows
                    .get(space_id)
                    .into_iter()
                    .flat_map(|window| window.rows.iter().flatten())
                    .filter_map(|row| match row {
                        crate::MemberListRow::Member(member) => {
                            Some((member.user_id.as_str(), member.nickname.as_deref()))
                        }
                        crate::MemberListRow::Group(_) => None,
                    }),
            );
        let mut seen = HashSet::new();
        members
            .filter(|(user_id, _nickname)| seen.insert(*user_id))
            .filter_map(|(user_id, nickname)| {
                let nickname = nickname.filter(|nickname| !nickname.is_empty());
                self.users.get(user_id).map(|user| (user, nickname))
            })
            .collect()
    }

    pub fn suggested_group_dm_recipients(&self) -> Vec<&User> {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        let relationship_users = self
            .relationships
            .iter()
            .filter_map(|relationship| self.relationship_user(relationship));
        let direct_message_users = self
            .direct_message_channels()
            .into_iter()
            .flat_map(|channel| channel.recipients.iter().flatten());
        let space_users = self.spaces.iter().flat_map(|space| {
            space
                .members
                .iter()
                .flatten()
                .map(|member| member.user_id.as_str())
                .chain(
                    self.searched_members
                        .get(&space.id)
                        .into_iter()
                        .flat_map(|members| members.keys().map(String::as_str)),
                )
                .chain(
                    self.member_list_windows
                        .get(&space.id)
                        .into_iter()
                        .flat_map(|window| window.rows.iter().flatten())
                        .filter_map(|row| match row {
                            crate::MemberListRow::Member(member) => Some(member.user_id.as_str()),
                            crate::MemberListRow::Group(_) => None,
                        }),
                )
                .filter_map(|user_id| self.users.get(user_id))
        });
        let mut seen = HashSet::new();
        relationship_users
            .chain(direct_message_users)
            .chain(space_users)
            .filter(|user| Some(user.id.as_str()) != current_user_id)
            .filter(|user| seen.insert(user.id.as_str()))
            .collect()
    }

    pub fn add_channel(&mut self, channel: Channel) {
        self.channels.insert(channel.id.clone(), channel);
    }

    fn is_own_user(&self, user_id: Option<&serde_json::Value>) -> bool {
        let Some(current_user_id) = self.current_user.as_ref().map(|user| user.id.as_str()) else {
            return false;
        };
        match user_id {
            Some(serde_json::Value::String(id)) => id == current_user_id,
            Some(serde_json::Value::Number(id)) => id.to_string() == current_user_id,
            _ => false,
        }
    }

    pub fn take_custom_status_schedule_update(
        &mut self,
    ) -> Option<Option<crate::custom_status::CustomStatusSchedule>> {
        self.pending_custom_status_schedule.take()
    }

    pub fn take_own_custom_activity_update(
        &mut self,
    ) -> Option<Option<crate::presence::PresenceActivity>> {
        self.pending_own_custom_activity.take()
    }

    pub fn take_presence_schedule_changed(&mut self) -> bool {
        std::mem::take(&mut self.presence_schedule_changed)
    }

    fn apply_presence(&mut self, update: PresenceUpdatePayload) {
        let is_own = self
            .current_user
            .as_ref()
            .is_some_and(|user| user.id == update.user_id);
        if is_own {
            let custom = crate::presence::parse_activities(&update.presence.activities)
                .into_iter()
                .find(|activity| activity.activity_type == "custom");
            self.pending_own_custom_activity = Some(custom);
        }
        self.presences.insert(update.user_id, update.presence);
    }

    pub fn presence_status_for_user(&self, user_id: &str) -> &str {
        self.presences
            .get(user_id)
            .map(|presence| presence.status.as_str())
            .unwrap_or("offline")
    }

    pub fn presence_status_for_channel(&self, channel: &Channel) -> &str {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        channel
            .recipients
            .as_deref()
            .into_iter()
            .flatten()
            .filter(|recipient| Some(recipient.id.as_str()) != current_user_id)
            .map(|recipient| self.presence_status_for_user(&recipient.id))
            .find(|status| matches!(*status, "online" | "idle" | "dnd"))
            .unwrap_or("offline")
    }

    pub fn onboarding_step(&self) -> Option<OnboardingStep> {
        self.onboarding_step
    }

    pub fn needs_onboarding(&self) -> bool {
        self.onboarding_step.is_some()
    }

    pub fn set_onboarding_step(&mut self, step: Option<OnboardingStep>) {
        if self.onboarding_step.is_some() {
            self.onboarding_step = step;
        }
    }

    pub fn last_seen_changelog_id(&self) -> Option<&str> {
        self.last_seen_changelog_id.as_deref()
    }

    pub fn mark_changelog_seen(&mut self, changelog_id: &str) {
        let is_newer = match self.last_seen_changelog_id.as_deref() {
            Some(watermark) => crate::changelogs::is_newer_changelog(changelog_id, Some(watermark)),
            None => true,
        };
        if is_newer {
            self.last_seen_changelog_id = Some(changelog_id.to_owned());
        }
    }

    fn apply_settings(&mut self, settings: UserSettings) {
        if let Some(theme_id) = settings.current_theme {
            self.current_theme_id = theme_id;
        }
        if let Some(space_positions) = settings.space_positions {
            self.space_positions = space_positions;
        }
        if let Some(prefer_embossed) = settings.prefer_embossed {
            self.prefer_embossed = prefer_embossed;
        }
        if let Some(current_icon) = settings.current_icon {
            self.current_icon = current_icon;
        }
        if let Some(onboarding_step) = settings.onboarding_step {
            self.set_onboarding_step(onboarding_step.as_deref().and_then(OnboardingStep::parse));
        }
        if let Some(Some(changelog_id)) = settings.last_seen_changelog_id {
            self.mark_changelog_seen(&changelog_id);
        }
        if let Some(show_tour) = settings.show_tour {
            self.show_tour = show_tour;
        }
        if let Some(profile_editor_tour_seen) = settings.profile_editor_tour_seen {
            self.profile_editor_tour_seen = profile_editor_tour_seen;
        }
        if let Some(reduced_motion) = settings.reduced_motion {
            self.reduced_motion = reduced_motion;
        }
        if let Some(cosmetic_animation) = settings.cosmetic_animation.as_deref() {
            self.cosmetic_animation =
                crate::cosmetics::CosmeticAnimationMode::parse(cosmetic_animation);
        }
        if let Some(high_contrast) = settings.high_contrast {
            self.high_contrast = high_contrast;
        }
        if let Some(default_member_list_visible) = settings.default_member_list_visible {
            self.default_member_list_visible = default_member_list_visible;
        }
        if let Some(ui_density) = settings.ui_density {
            self.ui_density = Some(ui_density);
        }
        if let Some(self_mute) = settings.preferred_self_mute {
            self.voice_preferences.self_mute = self_mute;
        }
        if let Some(self_deaf) = settings.preferred_self_deaf {
            self.voice_preferences.self_deaf = self_deaf;
        }
        self.message_preferences
            .apply(&settings.message_preferences);
        self.notification_preferences
            .apply(&settings.notification_preferences);
        self.privacy_preferences
            .apply(&settings.privacy_preferences);
        if let Some(nsfw_enabled) = settings.nsfw_enabled {
            self.nsfw_enabled = nsfw_enabled;
            if nsfw_enabled {
                self.age_verification_pending = false;
            }
        }
    }

    pub fn space_is_nsfw_locked(&self, space_id: &str) -> bool {
        !self.nsfw_enabled
            && self
                .spaces
                .iter()
                .any(|space| space.id == space_id && space.is_nsfw())
    }

    pub fn channel_is_nsfw(&self, channel_id: &str) -> bool {
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        channel.nsfw == Some(true)
            || channel.space_id.as_deref().is_some_and(|space_id| {
                self.spaces
                    .iter()
                    .any(|space| space.id == space_id && space.is_nsfw())
            })
    }

    pub fn channel_is_nsfw_locked(&self, channel_id: &str) -> bool {
        !self.nsfw_enabled && self.channel_is_nsfw(channel_id)
    }

    fn apply_member_list(&mut self, payload: MemberListWindowPayload) {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.clone());
        for operation in &payload.ops {
            let items: Vec<&MemberListWindowItem> = match operation {
                MemberListWindowOperation::Insert { item, .. }
                | MemberListWindowOperation::Update { item, .. } => item.iter().collect(),
                MemberListWindowOperation::Sync { items, .. } => items.iter().flatten().collect(),
                MemberListWindowOperation::Delete { .. } => Vec::new(),
            };
            for item in items {
                let MemberListWindowItem::Member { member } = item else {
                    continue;
                };
                if current_user_id.as_deref() == Some(member.user_id.as_str()) {
                    continue;
                }
                if let Some(presence) = member.presence.clone() {
                    self.presences.insert(member.user_id.clone(), presence);
                }
            }
        }
        self.member_list_windows
            .entry(payload.space_id.clone())
            .or_default()
            .apply(payload);
    }

    pub fn positioned_spaces(&self) -> Vec<&Space> {
        if self.space_positions.is_empty() {
            return self.spaces.iter().collect();
        }
        let mut seen_space_ids = HashSet::new();
        let positioned = self
            .space_positions
            .iter()
            .filter(|space_id| seen_space_ids.insert(space_id.as_str()))
            .filter_map(|space_id| self.spaces.iter().find(|space| &space.id == space_id));
        let unpositioned = self
            .spaces
            .iter()
            .filter(|space| !self.space_positions.contains(&space.id));
        positioned.chain(unpositioned).collect()
    }

    pub fn move_space(&mut self, old_index: usize, new_index: usize) -> Option<Vec<String>> {
        let mut space_ids: Vec<String> = self
            .positioned_spaces()
            .into_iter()
            .map(|space| space.id.clone())
            .collect();
        if old_index == new_index || old_index.max(new_index) >= space_ids.len() {
            return None;
        }
        let space_id = space_ids.remove(old_index);
        space_ids.insert(new_index, space_id);
        self.space_positions = space_ids.clone();
        Some(space_ids)
    }

    pub fn total_mention_count(&self) -> u32 {
        self.channels
            .values()
            .map(|channel| self.channel_unread(channel).display_mention_count)
            .sum()
    }

    pub fn set_current_theme_id(&mut self, theme_id: Option<String>) {
        self.current_theme_id = theme_id;
    }

    pub fn apply_channel_order(&mut self, updates: &[crate::channel_order::ChannelOrderUpdate]) {
        for update in updates {
            if let Some(channel) = self.channels.get_mut(&update.id) {
                channel.parent_id = update.parent_id.clone();
                channel.position = update.position;
            }
        }
    }

    pub fn upsert_channel(&mut self, mut channel: Channel) {
        if let Some(existing) = self.channels.get_mut(&channel.id) {
            if channel.recipients.is_none() {
                channel.recipients = existing.recipients.take();
            }
            if channel.last_message_id.is_none() {
                channel.last_message_id = existing.last_message_id.take();
            }
            if channel.overwrites.is_none() {
                channel.overwrites = existing.overwrites.take();
            }
            if channel.nsfw.is_none() {
                channel.nsfw = existing.nsfw;
            }
            match (&mut channel.thread, existing.thread.take()) {
                (Some(thread), Some(previous)) if thread.joined.is_none() => {
                    thread.joined = previous.joined;
                }
                (None, previous) => channel.thread = previous,
                _ => {}
            }
        }
        self.channels.insert(channel.id.clone(), channel);
    }

    pub fn threads_for_parent(&self, parent_id: &str) -> Vec<&Channel> {
        let mut threads: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| {
                channel.is_thread() && channel.parent_id.as_deref() == Some(parent_id)
            })
            .collect();
        threads.sort_by(|first, second| {
            let activity = |channel: &Channel| {
                channel
                    .thread
                    .as_ref()
                    .map(|thread| thread.last_activity_at.clone())
                    .unwrap_or_default()
            };
            activity(second).cmp(&activity(first))
        });
        threads
    }

    pub fn active_threads_for_parent(&self, parent_id: &str) -> Vec<&Channel> {
        self.threads_for_parent(parent_id)
            .into_iter()
            .filter(|thread| !thread.thread_archived())
            .collect()
    }

    pub fn joined_active_threads_for_parent(&self, parent_id: &str) -> Vec<&Channel> {
        self.active_threads_for_parent(parent_id)
            .into_iter()
            .filter(|thread| thread.thread_joined() && self.can_view_channel(&thread.id))
            .collect()
    }

    pub fn thread_for_starter_message(&self, message_id: &str) -> Option<&Channel> {
        self.channels.values().find(|channel| {
            channel.is_thread()
                && channel
                    .thread
                    .as_ref()
                    .and_then(|thread| thread.starter_message_id.as_deref())
                    == Some(message_id)
        })
    }

    pub fn is_thread_owner(&self, thread_id: &str) -> bool {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        self.channels
            .get(thread_id)
            .and_then(|channel| channel.thread.as_ref())
            .and_then(|thread| thread.owner_id.as_deref())
            .is_some_and(|owner_id| Some(owner_id) == current_user_id)
    }

    pub fn set_thread_joined(&mut self, thread_id: &str, joined: bool) {
        if let Some(thread) = self
            .channels
            .get_mut(thread_id)
            .and_then(|channel| channel.thread.as_mut())
        {
            thread.joined = Some(joined);
        }
    }

    pub fn remove_thread(&mut self, thread_id: &str) {
        if self
            .channels
            .get(thread_id)
            .is_some_and(|channel| channel.is_thread())
        {
            self.channels.remove(thread_id);
        }
        self.forum_first_messages.remove(thread_id);
    }

    pub fn remove_threads_of_parent(&mut self, parent_id: &str) {
        let removed: Vec<String> = self
            .channels
            .values()
            .filter(|channel| {
                channel.is_thread() && channel.parent_id.as_deref() == Some(parent_id)
            })
            .map(|channel| channel.id.clone())
            .collect();
        for thread_id in removed {
            self.channels.remove(&thread_id);
            self.forum_first_messages.remove(&thread_id);
        }
    }

    pub fn is_forum_post(&self, channel_id: &str) -> bool {
        self.channels
            .get(channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.parent_id.as_deref())
            .and_then(|parent_id| self.channels.get(parent_id))
            .is_some_and(Channel::is_forum)
    }

    pub fn forum_first_message(&self, post_id: &str) -> Option<&mutualzz_protocol::Message> {
        self.forum_first_messages
            .get(post_id)
            .and_then(|messages| messages.messages().first())
    }

    pub fn set_forum_first_message(&mut self, message: mutualzz_protocol::Message) {
        if message.id != message.channel_id {
            return;
        }
        let mut messages = crate::messages::ChannelMessages::new(message.channel_id.clone());
        messages.load_history(vec![message]);
        self.forum_first_messages
            .insert(messages.channel_id().to_owned(), messages);
    }

    pub fn toggle_forum_first_message_reaction(
        &mut self,
        post_id: &str,
        emoji: &mutualzz_protocol::ReactionEmoji,
    ) -> Option<bool> {
        self.forum_first_messages
            .get_mut(post_id)?
            .toggle_reaction(post_id, emoji)
    }

    pub fn prune_forum_post_tags(&mut self, forum_id: &str, valid_tag_ids: &[String]) {
        for channel in self.channels.values_mut() {
            if !channel.is_thread() || channel.parent_id.as_deref() != Some(forum_id) {
                continue;
            }
            if let Some(thread) = channel.thread.as_mut() {
                thread
                    .applied_tag_ids
                    .retain(|tag_id| valid_tag_ids.contains(tag_id));
            }
        }
    }

    fn is_forum_first_message_event(&self, name: &str, data: &serde_json::Value) -> bool {
        let Some(channel_id) = data.get("channelId").and_then(serde_json::Value::as_str) else {
            return false;
        };
        if self.forum_first_messages.contains_key(channel_id) {
            return true;
        }
        name == "MESSAGE_CREATE"
            && data.get("id").and_then(serde_json::Value::as_str) == Some(channel_id)
            && self.is_forum_post(channel_id)
    }

    fn apply_forum_first_message_event(&mut self, message_event: crate::messages::MessageEvent) {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.clone());
        match message_event {
            crate::messages::MessageEvent::Created(message) => {
                self.set_forum_first_message(message);
            }
            crate::messages::MessageEvent::Deleted(payload) if payload.id == payload.channel_id => {
                self.forum_first_messages.remove(&payload.channel_id);
            }
            other => {
                let channel_id = other.channel_id().to_owned();
                if let Some(messages) = self.forum_first_messages.get_mut(&channel_id) {
                    messages.apply(other, current_user_id.as_deref());
                }
            }
        }
    }

    fn note_thread_message(&mut self, message: &mutualzz_protocol::Message) {
        let is_mine =
            self.current_user.as_ref().map(|user| user.id.as_str()) == message.author_id.as_deref();
        let Some(thread) = self
            .channels
            .get_mut(&message.channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.thread.as_mut())
        else {
            return;
        };
        thread.message_count += 1;
        thread.last_activity_at = message.created_at.clone();
        thread.archived = false;
        if is_mine {
            thread.joined = Some(true);
        }
    }

    pub fn note_thread_message_deleted(&mut self, channel_id: &str) {
        if let Some(thread) = self
            .channels
            .get_mut(channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.thread.as_mut())
        {
            thread.message_count = thread.message_count.saturating_sub(1);
        }
    }

    fn apply_thread_members_update(
        &mut self,
        payload: mutualzz_protocol::ThreadMembersUpdatePayload,
    ) {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.clone());
        let Some(thread) = self
            .channels
            .get_mut(&payload.thread_id)
            .and_then(|channel| channel.thread.as_mut())
        else {
            return;
        };
        thread.member_count = payload.member_count;
        let Some(current_user_id) = current_user_id else {
            return;
        };
        if payload.added_user_ids.contains(&current_user_id) {
            thread.joined = Some(true);
        }
        if payload.removed_user_ids.contains(&current_user_id) {
            thread.joined = Some(false);
            let is_private = self
                .channels
                .get(&payload.thread_id)
                .is_some_and(|channel| channel.is_private_thread());
            if is_private && !self.can_view_channel(&payload.thread_id) {
                self.channels.remove(&payload.thread_id);
            }
        }
    }

    pub fn known_member_role_ids(&self, user_id: &str) -> Option<(&Space, Vec<String>)> {
        self.spaces.iter().find_map(|space| {
            if let Some(member) = space
                .members
                .iter()
                .flatten()
                .find(|member| member.user_id == user_id)
            {
                self.member_access.touch(&space.id, user_id);
                return Some((space, member.role_ids()));
            }
            let window = self.member_list_windows.get(&space.id)?;
            window.rows.iter().flatten().find_map(|row| match row {
                crate::MemberListRow::Member(member) if member.user_id == user_id => Some((
                    space,
                    member
                        .roles
                        .iter()
                        .flatten()
                        .map(|role| role.role_id.clone())
                        .collect(),
                )),
                _ => None,
            })
        })
    }

    pub fn space_has_member(&self, space: &Space, user_id: &str) -> bool {
        space
            .members
            .iter()
            .flatten()
            .any(|member| member.user_id == user_id)
            || self
                .member_list_windows
                .get(&space.id)
                .is_some_and(|window| {
                    window.rows.iter().flatten().any(|row| {
                    matches!(row, crate::MemberListRow::Member(member) if member.user_id == user_id)
                })
                })
    }

    pub fn mutual_spaces(&self, user_id: &str, max_items: usize) -> Vec<&Space> {
        self.spaces
            .iter()
            .filter(|space| self.space_has_member(space, user_id))
            .take(max_items)
            .collect()
    }

    pub fn i_blocked(&self, user_id: &str) -> bool {
        let Some(current_user_id) = self.current_user.as_ref().map(|user| user.id.as_str()) else {
            return false;
        };
        self.relationships.iter().any(|relationship| {
            relationship.relationship_type == mutualzz_protocol::RELATIONSHIP_BLOCKED
                && relationship.user_id == current_user_id
                && self.relationship_other_user_id(relationship) == Some(user_id)
        })
    }

    pub fn blocked_user_ids(&self) -> std::collections::HashSet<String> {
        let Some(current_user_id) = self.current_user.as_ref().map(|user| user.id.as_str()) else {
            return std::collections::HashSet::new();
        };
        self.relationships
            .iter()
            .filter(|relationship| {
                relationship.relationship_type == mutualzz_protocol::RELATIONSHIP_BLOCKED
                    && relationship.user_id == current_user_id
            })
            .map(|relationship| relationship.other_user_id.clone())
            .collect()
    }

    pub fn is_friend(&self, user_id: &str) -> bool {
        self.friends()
            .into_iter()
            .any(|relationship| self.relationship_other_user_id(relationship) == Some(user_id))
    }

    pub fn own_space_member(&self, space_id: &str) -> Option<&SpaceMember> {
        let user_id = self.current_user.as_ref()?.id.as_str();
        self.spaces
            .iter()
            .find(|space| space.id == space_id)?
            .members
            .as_ref()?
            .iter()
            .find(|member| member.user_id == user_id)
    }

    pub fn owns_space(&self, space_id: &str) -> bool {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        self.spaces.iter().any(|space| {
            space.id == space_id
                && space.owner_id.is_some()
                && space.owner_id.as_deref() == current_user_id
        })
    }

    pub fn own_space_permissions(&self, space_id: &str) -> u64 {
        let Some(user_id) = self.current_user.as_ref().map(|user| user.id.as_str()) else {
            return 0;
        };
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return 0;
        };
        let Some(member) = self.own_space_member(space_id) else {
            return 0;
        };
        crate::permissions::apply_verification_bits(
            crate::permissions::apply_timeout_bits(
                crate::permissions::member_base_permissions(space, user_id, &member.role_ids()),
                member.timeout_until.as_deref(),
            ),
            self.own_verification_block(space_id).as_ref(),
        )
    }

    pub fn can_act_on_minecraft_player(
        &self,
        space_id: &str,
        permission: u64,
        linked_user_id: Option<&str>,
    ) -> bool {
        let Some(actor) = self.own_space_member(space_id) else {
            return false;
        };
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return false;
        };
        let linked_role_ids =
            linked_user_id.and_then(|user_id| self.space_member_role_ids(space, user_id));
        crate::roles::can_act_on_minecraft_player(
            &crate::roles::MinecraftPlayerCheck {
                space,
                actor_id: &actor.user_id,
                actor_role_ids: &actor.role_ids(),
                actor_permissions: self.own_space_permissions(space_id),
                linked_user_id,
                linked_role_ids: linked_role_ids.as_deref(),
            },
            permission,
        )
    }

    fn space_member_role_ids(&self, space: &Space, user_id: &str) -> Option<Vec<String>> {
        if let Some(member) = space
            .members
            .iter()
            .flatten()
            .find(|member| member.user_id == user_id)
        {
            return Some(member.role_ids());
        }
        self.member_list_windows
            .get(&space.id)?
            .rows
            .iter()
            .flatten()
            .find_map(|row| match row {
                crate::MemberListRow::Member(member) if member.user_id == user_id => Some(
                    member
                        .roles
                        .iter()
                        .flatten()
                        .map(|role| role.role_id.clone())
                        .collect(),
                ),
                _ => None,
            })
    }

    pub fn own_verification_block(
        &self,
        space_id: &str,
    ) -> Option<crate::permissions::VerificationBlock> {
        let user = self.current_user.as_ref()?;
        let space = self.spaces.iter().find(|space| space.id == space_id)?;
        if space.owner_id.as_deref() == Some(user.id.as_str()) {
            return None;
        }
        let member = self.own_space_member(space_id)?;
        let role_ids = member.role_ids();
        let role_bits = crate::permissions::member_base_permissions(space, &user.id, &role_ids);
        if let Some(block) = crate::permissions::rules_screening_block(
            space.rules_screening_enabled.unwrap_or(false),
            member.flags,
            role_bits,
        ) {
            return Some(block);
        }
        let level = space.verification_level.unwrap_or_default();
        if level == crate::permissions::VERIFICATION_LEVEL_NONE {
            return None;
        }
        let extra_role_count = role_ids
            .iter()
            .filter(|role_id| role_id.as_str() != space_id)
            .count();
        if crate::permissions::is_verification_exempt(role_bits, extra_role_count) {
            return None;
        }
        crate::permissions::verification_block_at(
            level,
            user.has_flag(mutualzz_protocol::USER_FLAG_VERIFIED),
            user.created_at.as_deref(),
            member.joined_at.as_deref(),
            chrono::Utc::now(),
        )
    }

    pub fn mark_onboarding_completed(&mut self, space_id: &str, rules_accepted: bool) {
        let Some(user_id) = self.current_user.as_ref().map(|user| user.id.clone()) else {
            return;
        };
        if let Some(member) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_mut())
            .and_then(|members| members.iter_mut().find(|member| member.user_id == user_id))
        {
            member.flags |= mutualzz_protocol::MEMBER_FLAG_ONBOARDING_COMPLETED;
            if rules_accepted {
                member.flags &= !mutualzz_protocol::MEMBER_FLAG_PENDING_RULES;
            }
        }
    }

    pub fn guide_rules_todo(&self, space_id: &str) -> Option<crate::space_guide::GuideRulesTodo> {
        let space = self.spaces.iter().find(|space| space.id == space_id)?;
        let flags = self
            .own_space_member(space_id)
            .map(|member| member.flags)
            .unwrap_or_default();
        crate::space_guide::guide_rules_todo(space.rules_screening_enabled.unwrap_or(false), flags)
    }

    pub fn mark_rules_accepted(&mut self, space_id: &str) {
        let Some(user_id) = self.current_user.as_ref().map(|user| user.id.clone()) else {
            return;
        };
        if let Some(member) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_mut())
            .and_then(|members| members.iter_mut().find(|member| member.user_id == user_id))
        {
            member.flags &= !mutualzz_protocol::MEMBER_FLAG_PENDING_RULES;
        }
    }

    pub fn own_timeout_ends_at(&self, space_id: &str) -> Option<chrono::DateTime<chrono::Utc>> {
        let member = self.own_space_member(space_id)?;
        let timeout_until = member.timeout_until.as_deref();
        crate::permissions::is_timed_out(timeout_until)
            .then(|| crate::permissions::timeout_ends_at(timeout_until))
            .flatten()
    }

    pub fn member_timeout_ends_at(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Option<chrono::DateTime<chrono::Utc>> {
        let member = self.known_space_member(space_id, user_id)?;
        let timeout_until = member.timeout_until.as_deref();
        crate::permissions::is_timed_out(timeout_until)
            .then(|| crate::permissions::timeout_ends_at(timeout_until))
            .flatten()
    }

    pub fn own_channel_permissions(&self, channel_id: &str) -> Option<u64> {
        let channel = self.channels.get(channel_id)?;
        if channel.is_thread() {
            let parent_id = channel.parent_id.as_deref()?;
            if !self.channels.contains_key(parent_id) {
                return Some(0);
            }
            let parent_bits = self.own_channel_permissions(parent_id)?;
            return Some(crate::permissions::thread_permission_bits(
                parent_bits,
                channel.is_private_thread(),
                channel.thread_joined(),
            ));
        }
        let space_id = channel.space_id.as_deref()?;
        let user_id = self.current_user.as_ref()?.id.as_str();
        let space = self.spaces.iter().find(|space| space.id == space_id)?;
        if space.roles.as_deref().unwrap_or_default().is_empty() {
            return Some(0);
        }
        let own_member = self.own_space_member(space_id);
        let member_role_ids = own_member
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let timeout_until = own_member.and_then(|member| member.timeout_until.clone());
        let base_bits = self.own_space_permissions(space_id);
        if crate::permissions::has_permission(
            base_bits,
            crate::permissions::PERMISSION_ADMINISTRATOR,
        ) {
            return Some(crate::permissions::ALL_BITS);
        }
        let parent_overwrites = channel
            .parent_id
            .as_ref()
            .and_then(|parent_id| self.channels.get(parent_id))
            .and_then(|parent| parent.overwrites.as_deref())
            .unwrap_or_default();
        Some(crate::permissions::apply_verification_bits(
            crate::permissions::apply_timeout_bits(
                crate::permissions::resolve_effective_channel_bits(
                    base_bits,
                    &crate::permissions::OverwriteTarget {
                        everyone_role_id: space_id,
                        member_role_ids: &member_role_ids,
                        user_id,
                    },
                    parent_overwrites,
                    channel.overwrites.as_deref().unwrap_or_default(),
                ),
                timeout_until.as_deref(),
            ),
            self.own_verification_block(space_id).as_ref(),
        ))
    }

    pub fn slowmode_applies(&self, channel_id: &str) -> bool {
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        channel.space_id.is_some()
            && channel.rate_limit_seconds() > 0
            && !self
                .has_channel_permission(channel_id, crate::permissions::PERMISSION_BYPASS_SLOWMODE)
    }

    pub fn start_slowmode(&mut self, channel_id: &str, seconds: u64) {
        if seconds == 0 {
            self.slowmode_ends_at.remove(channel_id);
            return;
        }
        self.slowmode_ends_at.insert(
            channel_id.to_owned(),
            Instant::now() + Duration::from_secs(seconds),
        );
    }

    pub fn clear_slowmode(&mut self, channel_id: &str) {
        self.slowmode_ends_at.remove(channel_id);
    }

    pub fn slowmode_remaining_seconds(&self, channel_id: &str) -> u64 {
        if !self.slowmode_applies(channel_id) {
            return 0;
        }
        self.slowmode_ends_at
            .get(channel_id)
            .map(|ends_at| {
                let remaining = ends_at.saturating_duration_since(Instant::now());
                remaining.as_millis().div_ceil(1000) as u64
            })
            .unwrap_or(0)
    }

    pub fn channel_access_context(
        &self,
        channel_id: &str,
    ) -> Option<crate::channel_access::ChannelAccessContext> {
        let channel = self.channels.get(channel_id)?;
        let space_id = channel.space_id.as_deref()?;
        let space = self.spaces.iter().find(|space| space.id == space_id)?;
        let parent = channel
            .parent_id
            .as_ref()
            .and_then(|parent_id| self.channels.get(parent_id));
        Some(crate::channel_access::ChannelAccessContext {
            space_id: space_id.to_owned(),
            roles: space.roles.clone().unwrap_or_default(),
            parent_drafts: parent.map(|parent| {
                crate::channel_overwrites::build_overwrite_draft_map(
                    parent.overwrites.as_deref().unwrap_or_default(),
                )
            }),
        })
    }

    pub fn is_channel_private(&self, channel_id: &str) -> bool {
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        let Some(context) = self.channel_access_context(channel_id) else {
            return false;
        };
        if channel.is_thread() || !context.roles.iter().any(|role| role.id == context.space_id) {
            return false;
        }
        let drafts = crate::channel_overwrites::build_overwrite_draft_map(
            channel.overwrites.as_deref().unwrap_or_default(),
        );
        crate::channel_access::is_channel_private(&drafts, &context)
    }

    pub fn has_channel_permission(&self, channel_id: &str, flag: u64) -> bool {
        match self.own_channel_permissions(channel_id) {
            None => true,
            Some(bits) => {
                crate::permissions::has_permission(
                    bits,
                    crate::permissions::PERMISSION_VIEW_CHANNEL,
                ) && crate::permissions::has_permission(bits, flag)
            }
        }
    }

    pub fn can_manage_threads(&self, channel_id: &str) -> bool {
        self.has_channel_permission(channel_id, crate::permissions::PERMISSION_MANAGE_THREADS)
    }

    pub fn can_create_thread(&self, channel_id: &str, is_private: bool) -> bool {
        self.has_channel_permission(
            channel_id,
            if is_private {
                crate::permissions::PERMISSION_CREATE_PRIVATE_THREADS
            } else {
                crate::permissions::PERMISSION_CREATE_PUBLIC_THREADS
            },
        )
    }

    pub fn can_add_thread_members(&self, thread_id: &str) -> bool {
        let Some(thread) = self.channels.get(thread_id) else {
            return false;
        };
        if !thread.is_private_thread() {
            return false;
        }
        let Some(bits) = self.own_channel_permissions(thread_id) else {
            return false;
        };
        let has = |flag| crate::permissions::has_permission(bits, flag);
        if !has(crate::permissions::PERMISSION_VIEW_CHANNEL)
            || !has(crate::permissions::PERMISSION_SEND_MESSAGES)
        {
            return false;
        }
        if has(crate::permissions::PERMISSION_MANAGE_THREADS) {
            return true;
        }
        thread.thread_joined()
            && !thread.thread_locked()
            && thread
                .thread
                .as_ref()
                .is_some_and(|metadata| metadata.invitable)
    }

    pub fn member_can_view_channel(
        &self,
        channel_id: &str,
        user_id: &str,
        member_role_ids: &[String],
    ) -> bool {
        let Some(channel) = self.channels.get(channel_id) else {
            return false;
        };
        let Some(space_id) = channel.space_id.as_deref() else {
            return false;
        };
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return false;
        };
        let base_bits =
            crate::permissions::member_base_permissions(space, user_id, member_role_ids);
        if crate::permissions::has_permission(
            base_bits,
            crate::permissions::PERMISSION_ADMINISTRATOR,
        ) {
            return true;
        }
        let parent_overwrites = channel
            .parent_id
            .as_ref()
            .and_then(|parent_id| self.channels.get(parent_id))
            .and_then(|parent| parent.overwrites.as_deref())
            .unwrap_or_default();
        let bits = crate::permissions::resolve_effective_channel_bits(
            base_bits,
            &crate::permissions::OverwriteTarget {
                everyone_role_id: space_id,
                member_role_ids,
                user_id,
            },
            parent_overwrites,
            channel.overwrites.as_deref().unwrap_or_default(),
        );
        crate::permissions::has_permission(bits, crate::permissions::PERMISSION_VIEW_CHANNEL)
    }

    pub fn can_view_channel(&self, channel_id: &str) -> bool {
        self.own_channel_permissions(channel_id).is_none_or(|bits| {
            crate::permissions::has_permission(bits, crate::permissions::PERMISSION_VIEW_CHANNEL)
        })
    }

    pub fn receive_space_members(
        &mut self,
        space_id: &str,
        members: Vec<mutualzz_protocol::SpaceMemberPayload>,
    ) {
        for member in &members {
            if let Some(user) = member.user.clone() {
                self.users.insert(user.id.clone(), user);
            }
        }
        let known = self
            .searched_members
            .entry(space_id.to_owned())
            .or_default();
        for member in members {
            self.member_access.touch(space_id, &member.user_id);
            known.insert(member.user_id.clone(), member);
        }
    }

    pub fn known_member_nickname(&self, space_id: &str, user_id: &str) -> Option<&str> {
        let space_member = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user_id))
            .map(|member| member.nickname.as_deref());
        let window_member = || {
            self.member_list_windows
                .get(space_id)
                .into_iter()
                .flat_map(|window| window.rows.iter().flatten())
                .find_map(|row| match row {
                    crate::MemberListRow::Member(member) if member.user_id == user_id => {
                        Some(member.nickname.as_deref())
                    }
                    _ => None,
                })
        };
        let searched_member = || {
            self.searched_members
                .get(space_id)
                .and_then(|members| members.get(user_id))
                .map(|member| member.nickname.as_deref())
        };
        space_member
            .or_else(window_member)
            .or_else(searched_member)
            .flatten()
            .filter(|nickname| !nickname.is_empty())
    }

    pub fn known_space_member(&self, space_id: &str, user_id: &str) -> Option<SpaceMember> {
        let space_member = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user_id))
            .cloned();
        let from_payload = |member: &mutualzz_protocol::SpaceMemberPayload| SpaceMember {
            space_id: Some(member.space_id.clone()),
            user_id: member.user_id.clone(),
            nickname: member.nickname.clone(),
            avatar: member.avatar.clone(),
            banner: member.banner.clone(),
            bio: member.bio.clone(),
            pronouns: member.pronouns.clone(),
            display_name_style: member.display_name_style.clone(),
            typing_emojis: member.typing_emojis.clone(),
            typing_emoji_animation: member.typing_emoji_animation.clone(),
            typing_text: member.typing_text.clone(),
            roles: member.roles.clone(),
            equipped_cosmetics: member.equipped_cosmetics.clone(),
            timeout_until: member.timeout_until.clone(),
            joined_at: member.joined_at.clone(),
            flags: 0,
        };
        let window_member = || {
            self.member_list_windows
                .get(space_id)
                .into_iter()
                .flat_map(|window| window.rows.iter().flatten())
                .find_map(|row| match row {
                    crate::MemberListRow::Member(member) if member.user_id == user_id => {
                        Some(from_payload(member))
                    }
                    _ => None,
                })
        };
        let searched_member = || {
            self.searched_members
                .get(space_id)
                .and_then(|members| members.get(user_id))
                .map(from_payload)
        };
        space_member.or_else(window_member).or_else(searched_member)
    }

    pub fn known_member_name_style(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Option<&mutualzz_protocol::DisplayNameStyle> {
        let space_member = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user_id))
            .map(|member| member.display_name_style.as_ref());
        let window_member = || {
            self.member_list_windows
                .get(space_id)
                .into_iter()
                .flat_map(|window| window.rows.iter().flatten())
                .find_map(|row| match row {
                    crate::MemberListRow::Member(member) if member.user_id == user_id => {
                        Some(member.display_name_style.as_ref())
                    }
                    _ => None,
                })
        };
        let searched_member = || {
            self.searched_members
                .get(space_id)
                .and_then(|members| members.get(user_id))
                .map(|member| member.display_name_style.as_ref())
        };
        space_member
            .or_else(window_member)
            .or_else(searched_member)
            .flatten()
    }

    pub fn known_member_avatar(&self, space_id: &str, user_id: &str) -> Option<&str> {
        let space_member = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user_id))
            .map(|member| member.avatar.as_deref());
        let window_member = || {
            self.member_list_windows
                .get(space_id)
                .into_iter()
                .flat_map(|window| window.rows.iter().flatten())
                .find_map(|row| match row {
                    crate::MemberListRow::Member(member) if member.user_id == user_id => {
                        Some(member.avatar.as_deref())
                    }
                    _ => None,
                })
        };
        let searched_member = || {
            self.searched_members
                .get(space_id)
                .and_then(|members| members.get(user_id))
                .map(|member| member.avatar.as_deref())
        };
        space_member
            .or_else(window_member)
            .or_else(searched_member)
            .flatten()
            .filter(|avatar| !avatar.is_empty())
    }

    pub fn known_member_cosmetics(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Option<&mutualzz_protocol::EquippedCosmetics> {
        let space_member = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user_id))
            .map(|member| member.equipped_cosmetics.as_ref());
        let window_member = || {
            self.member_list_windows
                .get(space_id)
                .into_iter()
                .flat_map(|window| window.rows.iter().flatten())
                .find_map(|row| match row {
                    crate::MemberListRow::Member(member) if member.user_id == user_id => {
                        Some(member.equipped_cosmetics.as_ref())
                    }
                    _ => None,
                })
        };
        let searched_member = || {
            self.searched_members
                .get(space_id)
                .and_then(|members| members.get(user_id))
                .map(|member| member.equipped_cosmetics.as_ref())
        };
        space_member
            .or_else(window_member)
            .or_else(searched_member)
            .flatten()
    }

    pub fn searched_member(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Option<&mutualzz_protocol::SpaceMemberPayload> {
        let member = self.searched_members.get(space_id)?.get(user_id)?;
        self.member_access.touch(space_id, user_id);
        Some(member)
    }

    fn touch_members_of(&self, space: &Space) {
        for member in space.members.iter().flatten() {
            self.member_access.touch(&space.id, &member.user_id);
        }
    }

    pub fn member_sweep_keep_ids(&self, space_id: &str) -> HashSet<String> {
        let mut keep_user_ids = HashSet::new();
        if let Some(owner_id) = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.owner_id.clone())
        {
            keep_user_ids.insert(owner_id);
        }
        if let Some(window) = self.member_list_windows.get(space_id) {
            for row in window.rows.iter().flatten() {
                if let crate::MemberListRow::Member(member) = row {
                    keep_user_ids.insert(member.user_id.clone());
                }
            }
        }
        for voice_state in self.voice_states.all() {
            if voice_state.space_id.as_deref() == Some(space_id) {
                keep_user_ids.insert(voice_state.user_id.clone());
            }
        }
        keep_user_ids
    }

    pub fn sweep_space_members(
        &mut self,
        space_id: &str,
        keep_user_ids: &HashSet<String>,
        now: Instant,
    ) {
        let Some(cutoff) = now.checked_sub(crate::member_access::IDLE_EVICTION) else {
            return;
        };
        let own_id = self.current_user.as_ref().map(|user| user.id.clone());
        let access = &self.member_access;
        let mut evicted = Vec::new();
        let mut should_keep = |user_id: &str| {
            let keep = own_id.as_deref() == Some(user_id)
                || keep_user_ids.contains(user_id)
                || access.accessed_since(space_id, user_id, cutoff);
            if !keep {
                evicted.push(user_id.to_owned());
            }
            keep
        };
        if let Some(searched) = self.searched_members.get_mut(space_id) {
            searched.retain(|user_id, _member| should_keep(user_id));
        }
        if let Some(members) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_mut())
        {
            members.retain(|member| should_keep(&member.user_id));
        }
        for user_id in evicted {
            self.member_access.forget(space_id, &user_id);
        }
    }

    fn remove_space_member(&mut self, space_id: &str, user_id: &str) {
        if let Some(members) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_mut())
        {
            members.retain(|member| member.user_id != user_id);
        }
        if let Some(searched) = self.searched_members.get_mut(space_id) {
            searched.remove(user_id);
        }
        self.member_access.forget(space_id, user_id);
    }

    pub fn update_space_member(&mut self, member: SpaceMember) {
        let Some(space_id) = member.space_id.clone() else {
            return;
        };
        if let Some(searched) = self
            .searched_members
            .get_mut(&space_id)
            .and_then(|members| members.get_mut(&member.user_id))
        {
            searched.nickname = member.nickname.clone();
            searched.avatar = member.avatar.clone();
            searched.display_name_style = member.display_name_style.clone();
            searched.banner = member.banner.clone();
            searched.bio = member.bio.clone();
            searched.pronouns = member.pronouns.clone();
            searched.equipped_cosmetics = member.equipped_cosmetics.clone();
            searched.timeout_until = member.timeout_until.clone();
            if member.roles.is_some() {
                searched.roles = member.roles.clone();
            }
        }
        if let Some(window) = self.member_list_windows.get_mut(&space_id) {
            for row in window.rows.iter_mut().flatten() {
                if let crate::MemberListRow::Member(row_member) = row
                    && row_member.user_id == member.user_id
                {
                    row_member.nickname = member.nickname.clone();
                    row_member.avatar = member.avatar.clone();
                    row_member.display_name_style = member.display_name_style.clone();
                    row_member.banner = member.banner.clone();
                    row_member.bio = member.bio.clone();
                    row_member.pronouns = member.pronouns.clone();
                    row_member.equipped_cosmetics = member.equipped_cosmetics.clone();
                    row_member.timeout_until = member.timeout_until.clone();
                }
            }
        }
        let Some(members) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.members.as_mut())
        else {
            return;
        };
        if let Some(existing) = members
            .iter_mut()
            .find(|existing| existing.user_id == member.user_id)
        {
            let roles = member.roles.clone().or_else(|| existing.roles.clone());
            *existing = SpaceMember { roles, ..member };
        }
    }

    pub fn change_member_role(&mut self, change: MemberRoleChange, add: bool) {
        if let Some(window) = self.member_list_windows.get_mut(&change.space_id) {
            for row in window.rows.iter_mut().flatten() {
                if let crate::MemberListRow::Member(member) = row
                    && member.user_id == change.user_id
                {
                    let roles = member.roles.get_or_insert_with(Vec::new);
                    roles.retain(|role| role.role_id != change.role_id);
                    if add {
                        roles.push(mutualzz_protocol::MemberRole {
                            role_id: change.role_id.clone(),
                        });
                    }
                }
            }
        }
        if let Some(searched) = self
            .searched_members
            .get_mut(&change.space_id)
            .and_then(|members| members.get_mut(&change.user_id))
        {
            let roles = searched.roles.get_or_insert_with(Vec::new);
            roles.retain(|role| role.role_id != change.role_id);
            if add {
                roles.push(mutualzz_protocol::MemberRole {
                    role_id: change.role_id.clone(),
                });
            }
        }
        let Some(member) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == change.space_id)
            .and_then(|space| space.members.as_mut())
            .and_then(|members| {
                members
                    .iter_mut()
                    .find(|member| member.user_id == change.user_id)
            })
        else {
            return;
        };
        let roles = member.roles.get_or_insert_with(Vec::new);
        roles.retain(|role| role.role_id != change.role_id);
        if add {
            roles.push(mutualzz_protocol::MemberRole {
                role_id: change.role_id,
            });
        }
    }

    pub fn channel_icon_emoji(&self, channel: &Channel) -> Option<ReactionEmoji> {
        let space_id = channel.space_id.as_deref()?;
        let expressions = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.expressions.as_deref())
            .unwrap_or_default();
        crate::forums::forum_emoji_to_reaction(
            expressions,
            channel.icon_emoji_id.as_deref(),
            channel.icon_emoji_name.as_deref(),
        )
    }

    pub fn find_expression(&self, expression_id: &str) -> Option<&Expression> {
        self.expressions
            .iter()
            .chain(
                self.spaces
                    .iter()
                    .flat_map(|space| space.expressions.as_deref().unwrap_or_default()),
            )
            .find(|expression| expression.id == expression_id)
    }

    pub fn forum_emoji(
        &self,
        emoji_id: Option<&str>,
        emoji_name: Option<&str>,
    ) -> Option<ReactionEmoji> {
        if let Some(emoji_id) = emoji_id {
            return self
                .find_expression(emoji_id)
                .map(|expression| ReactionEmoji::Expression {
                    expression: expression.clone(),
                });
        }
        crate::forums::forum_emoji_to_reaction(&[], None, emoji_name)
    }

    pub(crate) fn add_expression(&mut self, expression: Expression) {
        let known_space = expression
            .space_id
            .as_deref()
            .and_then(|space_id| self.spaces.iter_mut().find(|space| space.id == space_id));
        if let Some(space) = known_space {
            let expressions = space.expressions.get_or_insert_with(Vec::new);
            expressions.retain(|existing| existing.id != expression.id);
            expressions.push(expression);
            return;
        }
        self.expressions
            .retain(|existing| existing.id != expression.id);
        self.expressions.push(expression);
    }

    fn update_expression(&mut self, expression: Expression) {
        let expressions = match expression.space_id.as_deref() {
            Some(space_id) => self
                .spaces
                .iter_mut()
                .find(|space| space.id == space_id)
                .and_then(|space| space.expressions.as_mut()),
            None => Some(&mut self.expressions),
        };
        if let Some(existing) = expressions.and_then(|expressions| {
            expressions
                .iter_mut()
                .find(|existing| existing.id == expression.id)
        }) {
            *existing = expression;
        }
    }

    fn add_space(&mut self, mut space: Space) {
        for channel in space.channels.take().unwrap_or_default() {
            self.channels.insert(channel.id.clone(), channel);
        }
        self.created_space_id = Some(space.id.clone());
        self.touch_members_of(&space);
        match self
            .spaces
            .iter()
            .position(|existing| existing.id == space.id)
        {
            Some(index) => self.spaces[index] = space,
            None => self.spaces.push(space),
        }
    }

    pub fn update_space(&mut self, mut update: Space) {
        let channels = update.channels.take();
        self.touch_members_of(&update);
        let Some(index) = self.spaces.iter().position(|space| space.id == update.id) else {
            for channel in channels.unwrap_or_default() {
                self.channels.insert(channel.id.clone(), channel);
            }
            self.spaces.push(update);
            return;
        };
        if let Some(channels) = channels {
            let kept: HashSet<String> = channels.iter().map(|channel| channel.id.clone()).collect();
            self.channels.retain(|channel_id, channel| {
                channel.space_id.as_deref() != Some(update.id.as_str())
                    || channel.is_thread()
                    || kept.contains(channel_id)
            });
            for channel in channels {
                self.channels.insert(channel.id.clone(), channel);
            }
        }
        if let Some(theme) = update.theme.clone() {
            self.add_custom_theme(theme);
        }
        let space = &mut self.spaces[index];
        space.name = update.name;
        space.description = update.description;
        space.theme_id = update.theme_id;
        space.theme = update.theme;
        space.icon = update.icon;
        space.owner_id = update.owner_id;
        space.flags = update.flags;
        space.vanity_code = update.vanity_code;
        space.vanity_channel_id = update.vanity_channel_id;
        space.system_channel_id = update.system_channel_id;
        space.system_channel_flags = update.system_channel_flags;
        space.verification_level = update.verification_level;
        space.default_notification_level = update.default_notification_level;
        if update.nsfw.is_some() {
            space.nsfw = update.nsfw;
        }
        space.banner = update.banner;
        space.banner_color = update.banner_color;
        space.invite_background = update.invite_background;
        space.locale = update.locale;
        space.traits = update.traits;
        space.links = update.links;
        space.show_links = update.show_links;
        space.game_ids = update.game_ids;
        space.rules_channel_id = update.rules_channel_id;
        space.guide_banner = update.guide_banner;
        if update.rules_screening_enabled.is_some() {
            space.rules_screening_enabled = update.rules_screening_enabled;
        }
        if let Some(members) = update.members {
            let existing = space.members.get_or_insert_with(Vec::new);
            for member in members {
                match existing
                    .iter()
                    .position(|known| known.user_id == member.user_id)
                {
                    Some(position) => existing[position] = member,
                    None => existing.push(member),
                }
            }
        }
        if let Some(roles) = update.roles {
            let existing = space.roles.get_or_insert_with(Vec::new);
            for role in roles {
                match existing.iter().position(|known| known.id == role.id) {
                    Some(position) => existing[position] = role,
                    None => existing.push(role),
                }
            }
        }
    }

    pub fn upsert_role(&mut self, role: Role) {
        let Some(space_id) = role.space_id.as_deref() else {
            return;
        };
        let Some(space) = self.spaces.iter_mut().find(|space| space.id == space_id) else {
            return;
        };
        let roles = space.roles.get_or_insert_with(Vec::new);
        match roles.iter().position(|existing| existing.id == role.id) {
            Some(index) => roles[index] = role,
            None => roles.push(role),
        }
    }

    pub fn remove_role(&mut self, space_id: &str, role_id: &str) {
        if let Some(roles) = self
            .spaces
            .iter_mut()
            .find(|space| space.id == space_id)
            .and_then(|space| space.roles.as_mut())
        {
            roles.retain(|role| role.id != role_id);
        }
    }

    pub fn set_current_user(&mut self, user: User) {
        self.apply_user_update(user, true);
    }

    pub fn set_discord_id(&mut self, discord_id: Option<String>) {
        if let Some(current) = self.current_user.as_mut() {
            current.discord_id = discord_id;
        }
    }

    pub fn remove_previous_avatar(&mut self, avatar: &str) {
        if let Some(previous) = self
            .current_user
            .as_mut()
            .and_then(|user| user.previous_avatars.as_mut())
        {
            previous.retain(|existing| existing != avatar);
        }
    }

    fn apply_user_update(&mut self, user: User, has_email: bool) {
        let is_self = self
            .current_user
            .as_ref()
            .is_some_and(|current| current.id == user.id);
        if is_self && !has_email {
            return;
        }
        self.users.insert(user.id.clone(), user.clone());
        if is_self {
            self.current_user = Some(user);
        }
    }

    pub fn add_users(&mut self, users: Vec<User>) {
        for user in users {
            self.users.entry(user.id.clone()).or_insert(user);
        }
    }

    pub fn find_user(&self, user_id: &str) -> Option<&User> {
        self.users
            .get(user_id)
            .or_else(|| self.current_user.as_ref().filter(|user| user.id == user_id))
    }

    pub fn find_user_by_username(&self, username: &str) -> Option<&User> {
        self.current_user
            .iter()
            .chain(self.users.values())
            .find(|user| user.username.eq_ignore_ascii_case(username))
    }

    pub fn find_role(&self, role_id: &str) -> Option<&Role> {
        self.spaces
            .iter()
            .flat_map(|space| space.roles.iter().flatten())
            .find(|role| role.id == role_id)
    }

    pub fn searchable_channel_name(&self, channel: &Channel) -> Option<String> {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        let recipients = channel
            .recipients
            .iter()
            .flatten()
            .filter(|recipient| Some(recipient.id.as_str()) != current_user_id);
        if channel.channel_type != ChannelType::Dm
            && let Some(name) = channel.name.as_ref().filter(|name| !name.is_empty())
        {
            return Some(name.clone());
        }
        let names: Vec<&str> = recipients.map(User::display_name).collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    pub fn roles_for_channel(&self, channel_id: &str) -> &[Role] {
        self.channels
            .get(channel_id)
            .and_then(|channel| channel.space_id.as_deref())
            .and_then(|space_id| self.spaces.iter().find(|space| space.id == space_id))
            .and_then(|space| space.roles.as_deref())
            .unwrap_or_default()
    }

    pub fn role_for_channel(&self, channel_id: &str, role_id: &str) -> Option<&Role> {
        self.roles_for_channel(channel_id)
            .iter()
            .find(|role| role.id == role_id)
    }

    fn add_channel_recipient(&mut self, payload: RecipientChangePayload) {
        let user = payload
            .user
            .clone()
            .or_else(|| self.users.get(&payload.user_id).cloned());
        let Some(user) = user else {
            return;
        };
        self.users.insert(user.id.clone(), user.clone());
        let Some(channel) = self.channels.get_mut(&payload.channel_id) else {
            return;
        };
        let recipients = channel.recipients.get_or_insert_with(Vec::new);
        if !recipients.iter().any(|existing| existing.id == user.id) {
            recipients.push(user);
        }
    }

    fn remove_channel_recipient(&mut self, channel_id: &str, user_id: &str) {
        if let Some(recipients) = self
            .channels
            .get_mut(channel_id)
            .and_then(|channel| channel.recipients.as_mut())
        {
            recipients.retain(|user| user.id != user_id);
        }
        if self.current_user.as_ref().map(|user| user.id.as_str()) == Some(user_id) {
            self.channels.remove(channel_id);
        }
    }

    pub fn add_custom_theme(&mut self, theme: mutualzz_protocol::ApiTheme) {
        match self
            .custom_themes
            .iter_mut()
            .find(|existing| existing.id == theme.id)
        {
            Some(existing) => *existing = theme,
            None => self.custom_themes.push(theme),
        }
    }

    pub fn remove_custom_theme(&mut self, theme_id: &str) {
        self.custom_themes.retain(|theme| theme.id != theme_id);
    }

    pub fn is_theme_saved(&self, theme_id: &str) -> bool {
        self.saved_theme_ids
            .iter()
            .any(|saved_id| saved_id == theme_id)
    }

    pub fn saved_themes(&self) -> Vec<&mutualzz_protocol::ApiTheme> {
        self.saved_theme_ids
            .iter()
            .filter_map(|saved_id| {
                self.custom_themes
                    .iter()
                    .find(|theme| &theme.id == saved_id)
            })
            .filter(|theme| !theme.is_removed())
            .collect()
    }

    pub fn add_saved_theme(&mut self, theme: mutualzz_protocol::ApiTheme) {
        let theme_id = theme.id.clone();
        if !self
            .custom_themes
            .iter()
            .any(|existing| existing.id == theme_id)
        {
            self.custom_themes.push(theme);
        }
        if !self.is_theme_saved(&theme_id) {
            self.saved_theme_ids.push(theme_id);
        }
    }

    pub fn remove_saved_theme(&mut self, theme_id: &str) {
        self.saved_theme_ids.retain(|saved_id| saved_id != theme_id);
    }

    pub fn space_theme_id(&self, space_id: &str) -> Option<&str> {
        self.spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.theme_id.as_deref())
    }

    pub fn set_space_invites(&mut self, space_id: &str, invites: Vec<crate::Invite>) {
        self.space_invites.insert(space_id.to_owned(), invites);
    }

    fn add_space_invite(&mut self, invite: crate::Invite) {
        let Some(space_id) = invite.space_id.clone() else {
            return;
        };
        if !self.spaces.iter().any(|space| space.id == space_id) {
            return;
        }
        let Some(invites) = self.space_invites.get_mut(&space_id) else {
            return;
        };
        match invites
            .iter_mut()
            .find(|existing| existing.code == invite.code)
        {
            Some(existing) => *existing = invite,
            None => invites.push(invite),
        }
    }

    fn update_space_invite(&mut self, invite: crate::Invite) {
        let Some(space_id) = invite.space_id.as_deref() else {
            return;
        };
        if let Some(existing) = self.space_invites.get_mut(space_id).and_then(|invites| {
            invites
                .iter_mut()
                .find(|existing| existing.code == invite.code)
        }) {
            *existing = invite;
        }
    }

    pub fn remove_space_invite(&mut self, space_id: &str, code: &str) {
        if let Some(invites) = self.space_invites.get_mut(space_id) {
            invites.retain(|invite| invite.code != code);
        }
    }

    pub fn clear_space_invites(&mut self, space_id: &str) {
        if let Some(invites) = self.space_invites.get_mut(space_id) {
            invites.clear();
        }
    }

    pub fn set_space_bans(&mut self, space_id: &str, bans: Vec<mutualzz_protocol::SpaceBan>) {
        self.space_bans.insert(space_id.to_owned(), bans);
    }

    fn add_space_ban(&mut self, ban: mutualzz_protocol::SpaceBan) {
        if !self.spaces.iter().any(|space| space.id == ban.space_id) {
            return;
        }
        let Some(bans) = self.space_bans.get_mut(&ban.space_id) else {
            return;
        };
        match bans
            .iter_mut()
            .find(|existing| existing.user_id == ban.user_id)
        {
            Some(existing) => *existing = ban,
            None => bans.push(ban),
        }
    }

    fn remove_space_ban(&mut self, space_id: &str, user_id: &str) {
        if let Some(bans) = self.space_bans.get_mut(space_id) {
            bans.retain(|ban| ban.user_id != user_id);
        }
    }

    fn remove_space(&mut self, space_id: &str) {
        self.space_invites.remove(space_id);
        self.space_bans.remove(space_id);
        self.spaces.retain(|space| space.id != space_id);
        self.channels
            .retain(|_id, channel| channel.space_id.as_deref() != Some(space_id));
        self.member_list_windows.remove(space_id);
        self.searched_members.remove(space_id);
        self.member_access.forget_space(space_id);
    }

    pub fn created_space_pending(&self) -> bool {
        self.created_space_id.is_some()
    }

    pub fn take_created_space(&mut self) -> Option<String> {
        self.created_space_id.take()
    }

    fn started_typing(&mut self, channel_id: String, user_id: String, now: Instant) {
        if self.current_user.as_ref().map(|user| user.id.as_str()) == Some(user_id.as_str()) {
            return;
        }
        if !self.channels.contains_key(&channel_id) {
            return;
        }
        let typists = self.typing.entry(channel_id).or_default();
        typists.retain(|(typist_id, _)| typist_id != &user_id);
        typists.push((user_id, now + TYPING_TIMEOUT));
    }

    fn stopped_typing(&mut self, channel_id: &str, user_id: &str) {
        if let Some(typists) = self.typing.get_mut(channel_id) {
            typists.retain(|(typist_id, _)| typist_id != user_id);
        }
    }

    pub fn typing_user_ids(&self, channel_id: &str, now: Instant) -> Vec<String> {
        self.typing
            .get(channel_id)
            .map(|typists| {
                typists
                    .iter()
                    .filter(|(_, expires_at)| *expires_at > now)
                    .map(|(user_id, _)| user_id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn next_typing_expiry(&self, channel_id: &str, now: Instant) -> Option<Instant> {
        self.typing
            .get(channel_id)?
            .iter()
            .map(|(_, expires_at)| *expires_at)
            .filter(|expires_at| *expires_at > now)
            .min()
    }

    fn insert_inbox_mention(&mut self, message: &mutualzz_protocol::Message) {
        let Some(account_id) = self.current_user.as_ref().map(|user| user.id.clone()) else {
            return;
        };
        if message.author_id.as_deref() == Some(account_id.as_str()) {
            return;
        }
        let space_id = self
            .channels
            .get(&message.channel_id)
            .and_then(|channel| channel.space_id.clone());
        let own_role_ids = space_id
            .as_deref()
            .and_then(|space_id| self.own_space_member(space_id))
            .map(|member| member.role_ids())
            .unwrap_or_default();
        if let Some(kind) =
            crate::inbox_mentions::mention_kind_for(message, &account_id, &own_role_ids)
        {
            self.mention_inbox
                .insert(message, kind, space_id.as_deref());
        }
    }

    fn update_last_message(&mut self, message: mutualzz_protocol::Message) {
        let is_older = self
            .channel_last_messages
            .get(&message.channel_id)
            .is_some_and(|existing| snowflake_value(&message.id) <= snowflake_value(&existing.id));
        if is_older {
            return;
        }
        self.channel_last_messages
            .insert(message.channel_id.clone(), message);
    }

    pub fn unread_direct_message_channels(&self) -> Vec<&Channel> {
        self.direct_message_channels()
            .into_iter()
            .filter(|channel| self.channel_unread(channel).is_unread)
            .collect()
    }

    pub fn rail_direct_message_channels(&self, open_channel_id: Option<&str>) -> Vec<&Channel> {
        self.direct_message_channels()
            .into_iter()
            .filter(|channel| {
                open_channel_id != Some(channel.id.as_str())
                    && self.channel_is_unread(channel)
                    && self.channel_unread(channel).display_mention_count > 0
                    && !(channel.channel_type == ChannelType::Dm
                        && channel
                            .recipients
                            .iter()
                            .flatten()
                            .any(|user| self.i_blocked(&user.id)))
            })
            .collect()
    }

    pub fn mentioned_channels(&self) -> Vec<&Channel> {
        let mut channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| {
                !channel.is_direct_message()
                    && self.channel_unread(channel).mention_count > 0
                    && self.can_view_channel(&channel.id)
            })
            .collect();
        channels.sort_by(|left, right| {
            match (
                left.last_message_id.as_deref(),
                right.last_message_id.as_deref(),
            ) {
                (Some(left_id), Some(right_id)) => {
                    snowflake_value(right_id).cmp(&snowflake_value(left_id))
                }
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        });
        channels
    }

    pub fn mark_channels_read(&mut self, channel_ids: &[String]) -> Vec<(String, String)> {
        channel_ids
            .iter()
            .filter_map(|channel_id| {
                let last_message_id = self.channels.get(channel_id)?.last_message_id.clone()?;
                let read_state = self.read_states.entry(channel_id.clone()).or_default();
                read_state.last_acked_id = Some(last_message_id.clone());
                read_state.mention_count = 0;
                Some((channel_id.clone(), last_message_id))
            })
            .collect()
    }

    fn note_new_message(&mut self, message: MessageReference) -> bool {
        if let Some(author_id) = message.author_id.as_deref() {
            self.stopped_typing(&message.channel_id, author_id);
        }
        let current_user_id = self.current_user.as_ref().map(|user| user.id.clone());
        let is_do_not_disturb = self.is_do_not_disturb();
        let own_role_ids: Vec<String> = self
            .channels
            .get(&message.channel_id)
            .and_then(|channel| channel.space_id.as_deref())
            .and_then(|space_id| self.own_space_member(space_id))
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let is_blocked = message
            .author_id
            .as_deref()
            .is_some_and(|author_id| self.i_blocked(author_id));
        let in_hidden_channel = self
            .channels
            .get(&message.channel_id)
            .and_then(|channel| channel.space_id.as_deref())
            .is_some_and(|space_id| {
                self.is_channel_hidden_by_follows(space_id, &message.channel_id)
            });
        let Some(channel) = self.channels.get_mut(&message.channel_id) else {
            return false;
        };
        channel.last_message_id = Some(message.id.clone());
        let is_direct_message = channel.is_direct_message();

        let read_state = self
            .read_states
            .entry(message.channel_id.clone())
            .or_default();
        let is_own_message =
            current_user_id.is_some() && message.author_id.as_deref() == current_user_id.as_deref();
        if is_own_message {
            read_state.last_acked_id = Some(message.id);
            read_state.mention_count = 0;
            return false;
        }
        if is_blocked {
            return false;
        }

        let mentions_current_user =
            message
                .mentions
                .iter()
                .any(|mention| match mention.mention_type.as_str() {
                    "user" => {
                        current_user_id.is_some()
                            && mention.id.as_deref() == current_user_id.as_deref()
                    }
                    _ if in_hidden_channel => false,
                    "role" => mention
                        .id
                        .as_ref()
                        .is_some_and(|role_id| own_role_ids.contains(role_id)),
                    "everyone" | "here" => true,
                    _ => false,
                });
        if is_direct_message || mentions_current_user {
            read_state.mention_count += 1;
            if !is_do_not_disturb {
                self.pending_notifications.push(MessageNotification {
                    content: message.content.unwrap_or_default(),
                    channel_id: message.channel_id,
                    message_id: message.id,
                    author: message.author,
                });
            }
        }
        mentions_current_user
    }

    pub fn is_do_not_disturb(&self) -> bool {
        self.current_user
            .as_ref()
            .and_then(|user| self.presences.get(&user.id))
            .is_some_and(|presence| presence.status == DO_NOT_DISTURB_STATUS)
    }

    pub fn current_status(&self) -> &str {
        self.current_user
            .as_ref()
            .and_then(|user| self.presences.get(&user.id))
            .map_or("online", |presence| presence.status.as_str())
    }

    pub fn set_own_status(&mut self, status: &str) -> Vec<serde_json::Value> {
        let Some(user_id) = self.current_user.as_ref().map(|user| user.id.clone()) else {
            return Vec::new();
        };
        let presence = self
            .presences
            .entry(user_id)
            .or_insert_with(|| PresencePayload {
                status: status.to_owned(),
                activities: Vec::new(),
                afk: None,
                since: None,
                device: None,
                updated_at: None,
            });
        presence.status = status.to_owned();
        presence.device = Some("desktop".to_owned());
        presence.activities.clone()
    }

    pub fn take_notifications(&mut self) -> Vec<MessageNotification> {
        std::mem::take(&mut self.pending_notifications)
    }

    pub fn take_space_removals(&mut self) -> Vec<SpaceRemovalNotice> {
        std::mem::take(&mut self.pending_space_removals)
    }

    pub fn take_user_fetches(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_user_fetches)
    }

    pub fn take_inbox_alerts(&mut self) -> Vec<crate::inbox::InboxAlert> {
        std::mem::take(&mut self.pending_inbox_alerts)
    }

    pub fn take_call_effects(&mut self) -> Vec<crate::voice::CallEffect> {
        std::mem::take(&mut self.pending_call_effects)
    }

    fn apply_call_effects(&mut self, effects: Vec<crate::voice::CallEffect>) {
        use crate::voice::CallEffect;
        for effect in effects {
            match effect {
                CallEffect::RemoveVoiceState {
                    user_id,
                    channel_id,
                } => {
                    let applies = channel_id.is_none()
                        || self
                            .voice_states
                            .get(&user_id)
                            .is_some_and(|state| state.channel_id == channel_id);
                    if applies {
                        self.voice_states.remove(&user_id);
                    }
                }
                CallEffect::RemoveChannelVoiceStates { channel_id } => {
                    let user_ids: Vec<String> = self
                        .voice_states
                        .by_channel(&channel_id)
                        .into_iter()
                        .map(|state| state.user_id.clone())
                        .collect();
                    for user_id in user_ids {
                        self.voice_states.remove(&user_id);
                    }
                }
                CallEffect::RemoteCallEnded { channel_id } => {
                    self.on_voice_remote_call_ended(&channel_id)
                }
                other => self.pending_call_effects.push(other),
            }
        }
    }

    fn apply_ack(&mut self, ack: MessageAckPayload) {
        if ack.state_type != READ_STATE_TYPE_MESSAGES {
            return;
        }
        let read_state = self.read_states.entry(ack.channel_id).or_default();
        if let Some(acked_id) = ack.last_acked_id {
            let is_newer = read_state
                .last_acked_id
                .as_deref()
                .is_none_or(|current| snowflake_value(&acked_id) >= snowflake_value(current));
            if is_newer {
                read_state.last_acked_id = Some(acked_id);
            }
        }
        read_state.mention_count = ack.mention_count;
    }

    pub fn mark_read(&mut self, channel_id: &str) -> Option<String> {
        let last_message_id = self.channels.get(channel_id)?.last_message_id.clone()?;
        let read_state = self.read_states.entry(channel_id.to_owned()).or_default();
        let already_read = read_state
            .last_acked_id
            .as_deref()
            .is_some_and(|acked| snowflake_value(acked) >= snowflake_value(&last_message_id));
        if already_read && read_state.mention_count == 0 {
            return None;
        }
        read_state.last_acked_id = Some(last_message_id.clone());
        read_state.mention_count = 0;
        Some(last_message_id)
    }

    pub fn merge_read_state(&mut self, payload: mutualzz_protocol::ReadStatePayload) {
        if payload.state_type != READ_STATE_TYPE_MESSAGES {
            return;
        }
        let read_state = self.read_states.entry(payload.id.clone()).or_default();
        let local_ahead = match (
            read_state.last_acked_id.as_deref(),
            payload.last_acked_id.as_deref(),
        ) {
            (Some(local), Some(server)) => snowflake_value(local) > snowflake_value(server),
            _ => false,
        };
        let newest_acked = match (
            read_state.last_acked_id.clone(),
            payload.last_acked_id.clone(),
        ) {
            (Some(local), Some(server)) => {
                if snowflake_value(&local) >= snowflake_value(&server) {
                    Some(local)
                } else {
                    Some(server)
                }
            }
            (local, server) => local.or(server),
        };
        read_state.last_acked_id = newest_acked;
        if !local_ahead {
            read_state.mention_count = payload.mention_count;
        }
        read_state.apply_payload(&payload);
    }

    pub fn space_default_notification_level(&self, space_id: &str) -> Option<u8> {
        self.spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.default_notification_level)
    }

    pub fn space_notification_level(&self, space_id: &str) -> u8 {
        self.space_notification_settings
            .get(space_id)
            .and_then(|settings| settings.level)
            .or_else(|| self.space_default_notification_level(space_id))
            .unwrap_or(DEFAULT_NOTIFICATION_LEVEL)
    }

    pub fn effective_notification_level(&self, channel: &Channel) -> u8 {
        resolve_effective_notification_level(
            channel
                .space_id
                .as_ref()
                .and_then(|space_id| self.space_notification_settings.get(space_id)),
            channel
                .space_id
                .as_deref()
                .and_then(|space_id| self.space_default_notification_level(space_id)),
            self.read_states.get(&channel.id),
            chrono::Utc::now(),
        )
    }

    pub fn channel_notification_muted(&self, channel_id: &str) -> bool {
        self.read_states
            .get(channel_id)
            .is_some_and(|state| state.is_channel_notification_muted(chrono::Utc::now()))
    }

    pub fn channel_unread(&self, channel: &Channel) -> UnreadSummary {
        let read_state = self.read_states.get(&channel.id);
        let mention_count = read_state.map_or(0, |state| state.mention_count);
        let notification_muted =
            self.effective_notification_level(channel) == NOTIFICATION_LEVEL_NOTHING;
        let is_unread = self.channel_is_unread(channel);
        UnreadSummary {
            is_unread: is_unread || mention_count > 0,
            mention_count,
            display_mention_count: if notification_muted { 0 } else { mention_count },
            notification_muted,
        }
    }

    pub fn combined_unread<'channels>(
        &self,
        channels: impl IntoIterator<Item = &'channels Channel>,
    ) -> UnreadSummary {
        channels
            .into_iter()
            .map(|channel| self.channel_unread(channel))
            .fold(UnreadSummary::default(), |total, summary| UnreadSummary {
                is_unread: total.is_unread || summary.is_unread,
                mention_count: total.mention_count + summary.mention_count,
                display_mention_count: total.display_mention_count + summary.display_mention_count,
                notification_muted: total.notification_muted && summary.notification_muted,
            })
    }

    pub fn unread_direct_message_count(&self) -> usize {
        self.channels
            .values()
            .filter(|channel| channel.is_direct_message() && self.channel_unread(channel).is_unread)
            .count()
    }

    pub fn mentioned_channel_count(&self) -> usize {
        self.channels
            .values()
            .filter(|channel| {
                !channel.is_direct_message() && self.channel_unread(channel).mention_count > 0
            })
            .count()
    }

    pub fn channel_is_unread(&self, channel: &Channel) -> bool {
        self.read_states.get(&channel.id).is_some_and(|state| {
            channel
                .last_message_id
                .as_deref()
                .is_some_and(|last_message_id| {
                    state.last_acked_id.as_deref().is_none_or(|acked| {
                        snowflake_value(last_message_id) > snowflake_value(acked)
                    })
                })
        })
    }

    pub fn flattened_space_channels(
        &self,
        space_id: &str,
        collapsed_categories: &HashSet<String>,
    ) -> Vec<&Channel> {
        let member_known = self.own_space_member(space_id).is_some();
        let all_space_channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| channel.space_id.as_deref() == Some(space_id) && !channel.is_thread())
            .collect();
        let viewable = |channel: &Channel| !member_known || self.can_view_channel(&channel.id);
        let categories_with_children: HashSet<&str> = all_space_channels
            .iter()
            .filter(|channel| channel.channel_type != ChannelType::Category && viewable(channel))
            .filter_map(|channel| channel.parent_id.as_deref())
            .collect();
        let space_channels: Vec<&Channel> = all_space_channels
            .into_iter()
            .filter(|channel| {
                if channel.channel_type == ChannelType::Category {
                    categories_with_children.contains(channel.id.as_str()) || viewable(channel)
                } else {
                    viewable(channel)
                }
            })
            .collect();
        let mut root_channels: Vec<&Channel> = space_channels
            .iter()
            .copied()
            .filter(|channel| channel.parent_id.is_none())
            .collect();
        root_channels.sort_by_key(|channel| channel.position);

        let mut flattened = Vec::new();
        for channel in root_channels {
            flattened.push(channel);
            if channel.channel_type == ChannelType::Category
                && !collapsed_categories.contains(&channel.id)
            {
                let mut children: Vec<&Channel> = space_channels
                    .iter()
                    .copied()
                    .filter(|child| child.parent_id.as_deref() == Some(channel.id.as_str()))
                    .collect();
                children.sort_by_key(|child| child.position);
                flattened.extend(children);
            }
        }
        flattened
    }

    pub fn channels_in_space(&self, space_id: &str) -> Vec<&Channel> {
        let mut channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| {
                channel.space_id.as_deref() == Some(space_id)
                    && channel.channel_type != ChannelType::Category
                    && !channel.is_thread()
            })
            .collect();
        channels.sort_by_key(|channel| channel.position);
        channels
    }

    pub fn direct_message_channels(&self) -> Vec<&Channel> {
        let mut channels: Vec<&Channel> = self
            .channels
            .values()
            .filter(|channel| channel.is_direct_message())
            .collect();
        channels.sort_by_key(|channel| {
            let read_state = self.read_states.get(&channel.id);
            let has_mentions = read_state.is_some_and(|state| state.mention_count > 0);
            let is_unread = read_state.is_some_and(|state| {
                channel
                    .last_message_id
                    .as_deref()
                    .is_some_and(|last_message_id| {
                        state.last_acked_id.as_deref().is_none_or(|acked| {
                            snowflake_value(last_message_id) > snowflake_value(acked)
                        })
                    })
            });
            Reverse((
                has_mentions,
                is_unread,
                snowflake_value(channel.last_message_id.as_deref().unwrap_or(&channel.id)),
            ))
        });
        channels
    }

    pub fn channel_searchable_name(&self, channel: &Channel) -> Option<String> {
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        let others = || {
            channel
                .recipients
                .iter()
                .flatten()
                .filter(move |user| Some(user.id.as_str()) != current_user_id)
        };
        if channel.channel_type == ChannelType::Dm {
            return others().next().map(|user| {
                self.users
                    .get(&user.id)
                    .unwrap_or(user)
                    .display_name()
                    .to_owned()
            });
        }
        if let Some(name) = channel.name.clone().filter(|name| !name.is_empty()) {
            return Some(name);
        }
        let names: Vec<&str> = others()
            .map(|user| user.display_name())
            .filter(|name| !name.is_empty())
            .collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    pub fn navigable_space_channels(&self, space_id: &str) -> Vec<&Channel> {
        if self.own_space_member(space_id).is_none() {
            return Vec::new();
        }
        self.flattened_space_channels(space_id, &HashSet::new())
            .into_iter()
            .filter(|channel| channel.channel_type == ChannelType::Text)
            .filter(|channel| self.can_view_channel(&channel.id))
            .collect()
    }

    pub fn adjacent_unread_channel(
        &self,
        active_channel_id: Option<&str>,
        direction: i64,
    ) -> Option<&Channel> {
        let active_space_id = active_channel_id
            .and_then(|channel_id| self.channels.get(channel_id))
            .and_then(|channel| channel.space_id.as_deref());
        let candidates = match active_space_id {
            Some(space_id) => self
                .navigable_space_channels(space_id)
                .into_iter()
                .filter(|channel| {
                    Some(channel.id.as_str()) == active_channel_id
                        || !self.is_channel_hidden_by_follows(space_id, &channel.id)
                })
                .collect(),
            None => self.direct_message_channels(),
        };
        let total = candidates.len() as i64;
        if total == 0 {
            return None;
        }
        let current_index = candidates
            .iter()
            .position(|channel| Some(channel.id.as_str()) == active_channel_id)
            .map(|index| index as i64);
        let start_index = current_index.unwrap_or(if direction == 1 { -1 } else { total });
        (1..=total).find_map(|step| {
            let index = (start_index + direction * step).rem_euclid(total) as usize;
            let candidate = candidates[index];
            if Some(candidate.id.as_str()) == active_channel_id {
                return None;
            }
            let muted = self
                .read_states
                .get(&candidate.id)
                .is_some_and(|state| state.is_muted());
            (self.channel_is_unread(candidate) && !muted).then_some(candidate)
        })
    }

    pub fn channel_label(&self, channel: &Channel) -> String {
        if !channel.is_direct_message() {
            return format!("# {}", channel.name.as_deref().unwrap_or("unnamed"));
        }
        if let Some(name) = channel.name.as_deref().filter(|name| !name.is_empty()) {
            return name.to_owned();
        }
        let current_user_id = self.current_user.as_ref().map(|user| user.id.as_str());
        let other_names: Vec<&str> = channel
            .recipients
            .iter()
            .flatten()
            .filter(|recipient| Some(recipient.id.as_str()) != current_user_id)
            .map(User::display_name)
            .collect();
        if other_names.is_empty() {
            "Direct message".to_owned()
        } else {
            format!("@ {}", other_names.join(", "))
        }
    }
}

fn snowflake_value(id: &str) -> u64 {
    id.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dispatch(name: &str, data: serde_json::Value) -> GatewayEvent {
        GatewayEvent::Dispatch {
            name: name.to_owned(),
            sequence: None,
            data,
        }
    }

    #[test]
    fn inbox_dispatches_update_the_stores_and_raise_alerts() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "MESSAGE_BOOKMARK_CREATE",
                serde_json::json!({ "messageId": "5", "channelId": "1", "createdAt": "2026-11-19T10:00:00.000Z" }),
            ))
            .unwrap();
        assert!(state.inbox.bookmarks.has("5"));
        state
            .apply(dispatch(
                "SCHEDULED_MESSAGE_UPDATE",
                serde_json::json!({
                    "id": "9",
                    "channelId": "1",
                    "scheduledFor": "2026-11-19T12:00:00.000Z",
                    "status": "failed",
                    "failureReason": "Missing access",
                    "createdAt": "2026-11-19T10:00:00.000Z"
                }),
            ))
            .unwrap();
        assert_eq!(state.inbox.scheduled_messages.failed_count(), 1);
        state
            .apply(dispatch(
                "NOTIFICATION_CREATE",
                serde_json::json!({ "id": "30", "type": "reminder", "createdAt": "2026-11-19T10:00:00.000Z" }),
            ))
            .unwrap();
        assert_eq!(state.inbox.notifications.unread_count, 1);
        let alerts: Vec<crate::inbox::InboxAlert> = state
            .take_inbox_alerts()
            .into_iter()
            .filter(|alert| {
                !matches!(
                    alert,
                    crate::inbox::InboxAlert::BookmarksChanged
                        | crate::inbox::InboxAlert::RemindersChanged
                )
            })
            .collect();
        assert_eq!(alerts.len(), 2);
        assert_eq!(
            alerts[0],
            crate::inbox::InboxAlert::ScheduledFailed("Missing access".to_owned())
        );
        assert!(state.take_inbox_alerts().is_empty());
    }

    #[test]
    fn own_space_member_tracks_updates_and_role_changes() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "s",
                    "user": { "id": "5", "username": "me", "globalName": null, "avatar": null, "defaultAvatar": null },
                    "spaces": [{
                        "id": "1",
                        "name": "Space",
                        "icon": null,
                        "ownerId": "9",
                        "channels": [],
                        "roles": [
                            { "id": "1", "color": null, "allow": "0", "deny": "0" },
                            { "id": "2", "color": null, "allow": (1u64 << 46).to_string(), "deny": "0" }
                        ],
                        "members": [{ "userId": "5", "nickname": "old", "roles": [] }]
                    }],
                    "channels": [],
                    "settings": null,
                    "readStates": []
                }),
            ))
            .unwrap();
        assert_eq!(
            state
                .own_space_member("1")
                .and_then(|member| member.nickname.as_deref()),
            Some("old")
        );
        assert_eq!(state.own_space_permissions("1"), 0);
        state
            .apply(dispatch(
                "SPACE_MEMBER_ROLE_ADD",
                json!({ "spaceId": "1", "userId": "5", "roleId": "2" }),
            ))
            .unwrap();
        assert!(crate::permissions::has_permission(
            state.own_space_permissions("1"),
            crate::permissions::PERMISSION_CHANGE_NICKNAME
        ));
        state
            .apply(dispatch(
                "SPACE_MEMBER_UPDATE",
                json!({ "spaceId": "1", "userId": "5", "nickname": "new" }),
            ))
            .unwrap();
        let member = state.own_space_member("1").unwrap();
        assert_eq!(member.nickname.as_deref(), Some("new"));
        assert_eq!(member.role_ids(), vec!["2".to_owned()]);
    }

    #[test]
    fn personal_expressions_follow_create_and_delete() {
        let mut state = ClientState::default();
        let expression = |id: &str, space: Option<&str>| {
            json!({
                "id": id,
                "type": 1,
                "name": "wave",
                "assetHash": "hash",
                "authorId": "1",
                "spaceId": space,
                "animated": false
            })
        };
        state
            .apply(dispatch("EXPRESSION_CREATE", expression("10", None)))
            .unwrap();
        state
            .apply(dispatch("EXPRESSION_CREATE", expression("11", Some("999"))))
            .unwrap();
        let ids: Vec<&str> = state
            .expressions
            .iter()
            .map(|expression| expression.id.as_str())
            .collect();
        assert_eq!(ids, vec!["10", "11"]);
        assert_eq!(state.expressions[0].expression_type, 1);
        state
            .apply(dispatch("EXPRESSION_DELETE", json!({ "id": "10" })))
            .unwrap();
        state
            .apply(dispatch(
                "EXPRESSION_DELETE",
                json!({ "id": "11", "spaceId": "999" }),
            ))
            .unwrap();
        let remaining: Vec<&str> = state
            .expressions
            .iter()
            .map(|expression| expression.id.as_str())
            .collect();
        assert_eq!(remaining, vec!["11"]);
    }

    #[test]
    fn expression_updates_replace_only_known_expressions() {
        let mut state = ClientState::default();
        let sound = |name: &str, volume: f64| {
            json!({
                "id": "30", "type": 2, "name": name, "assetHash": "hash", "authorId": "1",
                "spaceId": null, "animated": false, "volume": volume, "emojiName": "📯",
                "durationMs": 1200
            })
        };
        state
            .apply(dispatch("EXPRESSION_UPDATE", sound("ghost", 0.4)))
            .unwrap();
        assert!(state.expressions.is_empty());
        state
            .apply(dispatch("EXPRESSION_CREATE", sound("airhorn", 1.0)))
            .unwrap();
        state
            .apply(dispatch("EXPRESSION_UPDATE", sound("horn", 0.4)))
            .unwrap();
        assert_eq!(state.expressions.len(), 1);
        assert_eq!(state.expressions[0].name, "horn");
        assert_eq!(state.expressions[0].sound_volume(), 0.4);
        assert_eq!(
            state.expressions[0].details.emoji_name.as_deref(),
            Some("📯")
        );
        assert_eq!(state.expressions[0].details.duration_ms, Some(1200));
    }

    #[test]
    fn space_expressions_follow_create_and_delete() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({ "id": "7", "name": "Space", "icon": null, "ownerId": "1", "channels": [] }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "EXPRESSION_CREATE",
                json!({ "id": "20", "type": 1, "name": "wave", "assetHash": "hash", "authorId": "1", "spaceId": "7", "animated": false }),
            ))
            .unwrap();
        let space_ids = |state: &ClientState| -> Vec<String> {
            state.spaces[0]
                .expressions
                .iter()
                .flatten()
                .map(|expression| expression.id.clone())
                .collect()
        };
        assert_eq!(space_ids(&state), vec!["20".to_owned()]);
        assert!(state.expressions.is_empty());
        state
            .apply(dispatch(
                "EXPRESSION_DELETE",
                json!({ "id": "20", "spaceId": "7" }),
            ))
            .unwrap();
        assert!(space_ids(&state).is_empty());
    }

    #[test]
    fn channel_icon_emoji_only_resolves_emoji_of_the_same_space() {
        let mut state = ClientState::default();
        for (space_id, expression_id) in [("7", "20"), ("8", "21")] {
            state
                .apply(dispatch(
                    "SPACE_CREATE",
                    json!({ "id": space_id, "name": "Space", "icon": null, "ownerId": "1", "channels": [] }),
                ))
                .unwrap();
            state
                .apply(dispatch(
                    "EXPRESSION_CREATE",
                    json!({ "id": expression_id, "type": 1, "name": "wave", "assetHash": "hash", "authorId": "1", "spaceId": space_id, "animated": false }),
                ))
                .unwrap();
        }
        let icon = |emoji_id: Option<&str>, emoji_name: Option<&str>| {
            let channel: Channel = serde_json::from_value(json!({
                "id": "30", "type": 2, "spaceId": "7", "position": 0,
                "iconEmojiId": emoji_id, "iconEmojiName": emoji_name
            }))
            .unwrap();
            state.channel_icon_emoji(&channel)
        };
        assert!(matches!(
            icon(Some("20"), None),
            Some(ReactionEmoji::Expression { expression }) if expression.id == "20"
        ));
        assert!(icon(Some("21"), None).is_none());
        assert!(matches!(
            icon(None, Some("🎮")),
            Some(ReactionEmoji::Unicode { value }) if value == "🎮"
        ));
        assert!(icon(None, None).is_none());
    }

    #[test]
    fn member_sweep_evicts_idle_members_outside_the_keep_set() {
        let mut state = ClientState {
            current_user: serde_json::from_value(json!({ "id": "1", "username": "me" })).ok(),
            ..ClientState::default()
        };
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "7", "name": "Space", "icon": null, "ownerId": "9", "channels": [],
                    "members": [{ "userId": "1" }, { "userId": "9" }, { "userId": "2" }]
                }),
            ))
            .unwrap();
        let searched = |user_id: &str| -> mutualzz_protocol::SpaceMemberPayload {
            serde_json::from_value(json!({ "spaceId": "7", "userId": user_id })).unwrap()
        };
        state.receive_space_members("7", vec![searched("3"), searched("4"), searched("5")]);

        let space_member_ids = |state: &ClientState| -> Vec<String> {
            state.spaces[0]
                .members
                .iter()
                .flatten()
                .map(|member| member.user_id.clone())
                .collect()
        };
        let searched_ids = |state: &ClientState| -> Vec<String> {
            let mut ids: Vec<String> = state.searched_members["7"].keys().cloned().collect();
            ids.sort();
            ids
        };

        let soon = Instant::now() + Duration::from_secs(60);
        state.sweep_space_members("7", &HashSet::new(), soon);
        assert_eq!(space_member_ids(&state), vec!["1", "9", "2"]);
        assert_eq!(searched_ids(&state), vec!["3", "4", "5"]);

        let later = Instant::now() + crate::member_access::IDLE_EVICTION + Duration::from_secs(60);
        state
            .member_access
            .touch_at("7", "4", later - Duration::from_secs(30));
        let mut keep_user_ids = HashSet::from(["5".to_owned()]);
        keep_user_ids.extend(state.member_sweep_keep_ids("7"));
        state.sweep_space_members("7", &keep_user_ids, later);
        assert_eq!(space_member_ids(&state), vec!["1", "9"]);
        assert_eq!(searched_ids(&state), vec!["4", "5"]);
        assert!(!state.member_access.accessed_since(
            "7",
            "2",
            Instant::now() - Duration::from_secs(1)
        ));
    }

    #[test]
    fn recipient_events_update_group_dms_and_drop_left_ones() {
        let mut state = ClientState {
            current_user: serde_json::from_value(json!({ "id": "1", "username": "me" })).ok(),
            ..ClientState::default()
        };
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "90", "type": 4, "position": 0, "recipients": [{ "id": "1", "username": "me" }] }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "CHANNEL_RECIPIENT_ADD",
                json!({ "channelId": "90", "userId": "2", "user": { "id": "2", "username": "friend" } }),
            ))
            .unwrap();
        assert_eq!(
            state.channels["90"].recipients.as_ref().map(Vec::len),
            Some(2)
        );
        state
            .apply(dispatch(
                "CHANNEL_RECIPIENT_REMOVE",
                json!({ "channelId": "90", "userId": "2" }),
            ))
            .unwrap();
        assert_eq!(
            state.channels["90"].recipients.as_ref().map(Vec::len),
            Some(1)
        );
        state
            .apply(dispatch(
                "CHANNEL_RECIPIENT_REMOVE",
                json!({ "channelId": "90", "userId": "1" }),
            ))
            .unwrap();
        assert!(!state.channels.contains_key("90"));
    }

    #[test]
    fn role_events_keep_space_roles_current() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "50", "name": "space",
                    "channels": [{ "id": "300", "type": 0, "position": 0, "spaceId": "50" }],
                    "roles": [{ "id": "7", "name": "mods", "color": "#ff0000", "position": 1 }]
                }),
            ))
            .unwrap();
        assert_eq!(
            state
                .role_for_channel("300", "7")
                .map(|role| role.name.as_str()),
            Some("mods")
        );

        state
            .apply(dispatch(
                "ROLE_UPDATE",
                json!({ "id": "7", "spaceId": "50", "name": "admins", "color": "#00ff00", "position": 1 }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "ROLE_CREATE",
                json!({ "id": "8", "spaceId": "50", "name": "helpers", "color": "#0000ff", "position": 2 }),
            ))
            .unwrap();
        assert_eq!(
            state
                .role_for_channel("300", "7")
                .map(|role| role.name.as_str()),
            Some("admins")
        );
        assert_eq!(
            state
                .role_for_channel("300", "8")
                .map(|role| role.name.as_str()),
            Some("helpers")
        );

        state
            .apply(dispatch(
                "ROLE_DELETE",
                json!({ "id": "7", "spaceId": "50" }),
            ))
            .unwrap();
        assert!(state.role_for_channel("300", "7").is_none());
        assert!(state.role_for_channel("999", "8").is_none());
    }

    #[test]
    fn own_user_update_needs_the_private_payload() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "USER_UPDATE",
                json!({ "id": "1", "username": "public" }),
            ))
            .unwrap();
        assert_eq!(
            state
                .current_user
                .as_ref()
                .map(|user| user.username.as_str()),
            Some("me")
        );
        state
            .apply(dispatch(
                "USER_UPDATE",
                json!({ "id": "1", "username": "renamed", "email": "me@example.com" }),
            ))
            .unwrap();
        let current = state.current_user.as_ref().unwrap();
        assert_eq!(current.username, "renamed");
        assert_eq!(current.email.as_deref(), Some("me@example.com"));
        state
            .apply(dispatch(
                "USER_UPDATE",
                json!({ "id": "2", "username": "alice2" }),
            ))
            .unwrap();
        assert_eq!(state.users["2"].username, "alice2");
    }

    fn state_with_dms() -> ClientState {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "me" },
                    "spaces": [],
                    "channels": [
                        {
                            "id": "100", "type": 3, "position": 0, "lastMessageId": "500",
                            "recipients": [
                                { "id": "1", "username": "me" },
                                { "id": "2", "username": "alice", "globalName": "Alice" }
                            ]
                        },
                        {
                            "id": "200", "type": 4, "position": 0, "lastMessageId": "900",
                            "recipients": [
                                { "id": "1", "username": "me" },
                                { "id": "3", "username": "bob" },
                                { "id": "4", "username": "carol" }
                            ]
                        }
                    ],
                    "mergedPresences": {
                        "2": { "status": "online", "activities": [] }
                    }
                }),
            ))
            .unwrap();
        state
    }

    #[test]
    fn do_not_disturb_follows_only_my_own_presence() {
        let mut state = state_with_dms();
        assert!(!state.is_do_not_disturb());
        state
            .apply(dispatch(
                "PRESENCE_UPDATE",
                json!({ "userId": "2", "presence": { "status": "dnd", "activities": [] } }),
            ))
            .unwrap();
        assert!(!state.is_do_not_disturb());
        state
            .apply(dispatch(
                "PRESENCE_UPDATE",
                json!({ "userId": "1", "presence": { "status": "dnd", "activities": [] } }),
            ))
            .unwrap();
        assert!(state.is_do_not_disturb());
    }

    #[test]
    fn server_event_names_update_presence_bulk_state_and_membership() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "PRESENCE_UPDATE",
                json!({ "userId": "3", "presence": { "status": "dnd", "activities": [] } }),
            ))
            .unwrap();
        assert_eq!(state.presence_status_for_user("3"), "dnd");
        state
            .apply(dispatch(
                "MESSAGE_ACK_BULK",
                json!([{ "channelId": "200", "lastMessageId": "900", "mentionCount": 0 }, null]),
            ))
            .unwrap();
        assert_eq!(
            state.read_states["200"].last_acked_id.as_deref(),
            Some("900")
        );
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "50", "name": "Guild",
                    "channels": [
                        { "id": "300", "type": 0, "position": 0, "spaceId": "50" },
                        { "id": "301", "type": 0, "position": 1, "spaceId": "50" }
                    ],
                    "members": [{ "userId": "3", "spaceId": "50" }]
                }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "CHANNEL_UPDATE_BULK",
                json!([{ "id": "300", "type": 0, "position": 5, "spaceId": "50" }]),
            ))
            .unwrap();
        assert_eq!(state.channels["300"].position, 5);
        state
            .apply(dispatch(
                "CHANNEL_DELETE_BULK",
                json!([{ "id": "301", "spaceId": "50" }]),
            ))
            .unwrap();
        assert!(!state.channels.contains_key("301"));
        state
            .apply(dispatch(
                "SPACE_MEMBER_ADD",
                json!({ "spaceId": "50", "userId": "4", "user": { "id": "4", "username": "carol" } }),
            ))
            .unwrap();
        assert_eq!(state.known_space_members("50").len(), 2);
        state
            .apply(dispatch(
                "SPACE_MEMBER_REMOVE",
                json!({ "spaceId": "50", "userId": "3" }),
            ))
            .unwrap();
        let remaining: Vec<String> = state
            .known_space_members("50")
            .into_iter()
            .map(|member| member.user_id)
            .collect();
        assert_eq!(remaining, vec!["4".to_owned()]);
        state
            .apply(dispatch(
                "SPACE_DELETE",
                json!({ "id": "50", "reason": "kicked" }),
            ))
            .unwrap();
        assert_eq!(
            state.take_space_removals(),
            vec![SpaceRemovalNotice {
                space_name: "Guild".to_owned(),
                banned: false,
            }]
        );
        assert!(state.spaces.iter().all(|space| space.id != "50"));
    }

    #[test]
    fn unread_navigation_follows_electron() {
        let mut state = state_with_dms();
        state.read_states.insert(
            "100".to_owned(),
            ReadState {
                last_acked_id: Some("400".to_owned()),
                ..ReadState::default()
            },
        );
        assert_eq!(
            state
                .adjacent_unread_channel(Some("200"), 1)
                .map(|channel| channel.id.as_str()),
            Some("100")
        );
        assert!(state.adjacent_unread_channel(Some("100"), 1).is_none());
        assert_eq!(state.direct_message_channels()[0].id, "100");
    }

    #[test]
    fn group_dm_suggestions_list_relationships_then_dm_recipients_once() {
        let mut state = state_with_dms();
        state.relationships = vec![mutualzz_protocol::Relationship {
            id: "r1".to_owned(),
            user_id: "1".to_owned(),
            other_user_id: "4".to_owned(),
            relationship_type: RELATIONSHIP_FRIEND,
        }];
        let carol = state.channels["200"].recipients.as_ref().unwrap()[2].clone();
        state.users.insert(carol.id.clone(), carol);
        let suggested: Vec<&str> = state
            .suggested_group_dm_recipients()
            .into_iter()
            .map(|user| user.id.as_str())
            .collect();
        assert_eq!(suggested, vec!["4", "3", "2"]);
    }

    #[test]
    fn direct_messages_sort_by_latest_message_and_label_the_other_people() {
        let state = state_with_dms();
        let labels: Vec<String> = state
            .direct_message_channels()
            .into_iter()
            .map(|channel| state.channel_label(channel))
            .collect();
        assert_eq!(labels, ["@ bob, carol", "@ Alice"]);
    }

    #[test]
    fn presence_is_loaded_and_live_updates_replace_the_user_status() {
        let mut state = state_with_dms();
        assert_eq!(state.presence_status_for_user("2"), "online");
        assert_eq!(
            state.presence_status_for_channel(&state.channels["100"]),
            "online"
        );

        state
            .apply(dispatch(
                "PRESENCE_UPDATE",
                json!({
                    "userId": "2",
                    "presence": { "status": "idle", "activities": [] }
                }),
            ))
            .unwrap();
        assert_eq!(state.presence_status_for_user("2"), "idle");
    }

    #[test]
    fn space_create_adds_and_selects_and_delete_removes_channels() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "900", "name": "New",
                    "channels": [{ "id": "901", "type": 0, "position": 0, "spaceId": "900" }]
                }),
            ))
            .unwrap();
        assert!(state.spaces.iter().any(|space| space.id == "900"));
        assert!(state.channels.contains_key("901"));
        assert_eq!(state.take_created_space().as_deref(), Some("900"));
        assert!(state.take_created_space().is_none());

        state
            .apply(dispatch("SPACE_DELETE", json!({ "id": "900" })))
            .unwrap();
        assert!(!state.spaces.iter().any(|space| space.id == "900"));
        assert!(!state.channels.contains_key("901"));
        assert!(state.channels.contains_key("100"));
    }

    #[test]
    fn space_update_renames_flags_and_replaces_the_channel_set() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "900", "name": "Old",
                    "channels": [
                        { "id": "901", "type": 0, "position": 0, "spaceId": "900" },
                        { "id": "902", "type": 0, "position": 1, "spaceId": "900" }
                    ]
                }),
            ))
            .unwrap();
        assert!(!state.spaces[0].is_in_lockdown());
        state
            .apply(dispatch(
                "SPACE_UPDATE",
                json!({
                    "id": "900", "name": "Renamed", "flags": "32",
                    "channels": [{ "id": "901", "type": 0, "position": 0, "spaceId": "900" }]
                }),
            ))
            .unwrap();
        let space = state.spaces.iter().find(|space| space.id == "900").unwrap();
        assert_eq!(space.name, "Renamed");
        assert!(space.is_in_lockdown());
        assert!(state.channels.contains_key("901"));
        assert!(!state.channels.contains_key("902"));
        assert!(state.channels.contains_key("100"));
    }

    #[test]
    fn typing_expires_ignores_self_and_clears_on_message() {
        let mut state = state_with_dms();
        let typing = |channel_id: &str, user_id: &str| {
            dispatch(
                "TYPING_START",
                json!({ "channelId": channel_id, "userId": user_id }),
            )
        };
        state.apply(typing("100", "2")).unwrap();
        state.apply(typing("100", "1")).unwrap();
        state.apply(typing("999", "2")).unwrap();
        let now = Instant::now();
        assert_eq!(state.typing_user_ids("100", now), vec!["2".to_owned()]);
        assert!(state.typing_user_ids("999", now).is_empty());
        assert!(
            state
                .typing_user_ids("100", now + TYPING_TIMEOUT + Duration::from_millis(1))
                .is_empty()
        );

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "700", "channelId": "100", "authorId": "2" }),
            ))
            .unwrap();
        assert!(state.typing_user_ids("100", Instant::now()).is_empty());
    }

    #[test]
    fn new_message_moves_a_direct_message_to_the_top() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1000", "channelId": "100" }),
            ))
            .unwrap();
        let first = state.direct_message_channels()[0];
        assert_eq!(first.id, "100");
    }

    #[test]
    fn unread_and_mentions_follow_messages_and_acks() {
        let mut state = state_with_dms();
        state.read_states.insert(
            "100".to_owned(),
            ReadState {
                last_acked_id: Some("500".to_owned()),
                ..ReadState::default()
            },
        );
        let summary = |state: &ClientState| state.channel_unread(&state.channels["100"]);
        assert_eq!(summary(&state), UnreadSummary::default());

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "600", "channelId": "100", "authorId": "2" }),
            ))
            .unwrap();
        assert_eq!(
            summary(&state),
            UnreadSummary {
                is_unread: true,
                mention_count: 1,
                display_mention_count: 1,
                notification_muted: false,
            }
        );

        assert_eq!(state.mark_read("100"), Some("600".to_owned()));
        assert_eq!(summary(&state), UnreadSummary::default());
        assert_eq!(state.mark_read("100"), None);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "700", "channelId": "100", "authorId": "1" }),
            ))
            .unwrap();
        assert_eq!(summary(&state), UnreadSummary::default());
    }

    #[test]
    fn messages_from_people_you_blocked_do_not_notify() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "RELATIONSHIP_CREATE",
                json!({
                    "id": "1", "userId": "1", "otherUserId": "2",
                    "type": mutualzz_protocol::RELATIONSHIP_BLOCKED
                }),
            ))
            .unwrap();
        assert!(state.blocked_user_ids().contains("2"));
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({
                    "id": "600", "channelId": "200", "authorId": "2", "content": "hi",
                    "createdAt": "2026-11-15T12:00:00.000+00:00", "edited": false,
                    "mentions": [{ "type": "user", "id": "1" }]
                }),
            ))
            .unwrap();
        assert_eq!(
            state.channels["200"].last_message_id.as_deref(),
            Some("600")
        );
        assert_eq!(
            state.channel_unread(&state.channels["200"]).mention_count,
            0
        );
        assert!(state.take_notifications().is_empty());
    }

    #[test]
    fn mentions_in_space_channels_count_only_when_they_target_you() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "300", "type": 0, "position": 0, "spaceId": "50" }),
            ))
            .unwrap();
        let mention_count =
            |state: &ClientState| state.channel_unread(&state.channels["300"]).mention_count;

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1001", "channelId": "300", "authorId": "2", "mentions": [{ "type": "user", "id": "9" }] }),
            ))
            .unwrap();
        assert_eq!(mention_count(&state), 0);
        assert!(state.channel_unread(&state.channels["300"]).is_unread);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1002", "channelId": "300", "authorId": "2", "mentions": [{ "type": "user", "id": "1" }] }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "1003", "channelId": "300", "authorId": "2", "mentions": [{ "type": "everyone" }] }),
            ))
            .unwrap();
        assert_eq!(mention_count(&state), 2);
    }

    fn thread_json(
        thread_id: &str,
        parent_id: &str,
        joined: bool,
        archived: bool,
    ) -> serde_json::Value {
        json!({
            "id": thread_id, "type": 5, "position": 0, "spaceId": "50", "parentId": parent_id,
            "name": format!("Thread {thread_id}"),
            "thread": {
                "archived": archived, "autoArchiveMinutes": 1440, "locked": false,
                "invitable": true, "messageCount": 0, "memberCount": 1,
                "lastActivityAt": "2026-12-13T10:00:00.000Z", "joined": joined
            }
        })
    }

    #[test]
    fn threads_stay_out_of_the_channel_list_and_follow_their_events() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "1", "type": 0, "position": 0, "spaceId": "50" }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "THREAD_CREATE",
                thread_json("10", "1", true, false),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "THREAD_CREATE",
                thread_json("11", "1", false, false),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "THREAD_CREATE",
                thread_json("12", "1", true, true),
            ))
            .unwrap();
        let listed: Vec<String> = state
            .flattened_space_channels("50", &HashSet::new())
            .into_iter()
            .map(|channel| channel.id.clone())
            .collect();
        assert_eq!(listed, ["1"]);
        assert!(!state.channels.contains_key("12"));
        let joined: Vec<String> = state
            .joined_active_threads_for_parent("1")
            .into_iter()
            .map(|thread| thread.id.clone())
            .collect();
        assert_eq!(joined, ["10"]);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "500", "channelId": "10", "content": "hi", "type": 0, "createdAt": "2026-12-13T10:01:00.000Z", "edited": false, "pinned": false, "attachments": [], "reactions": [], "mentions": [] }),
            ))
            .unwrap();
        assert_eq!(state.channels["10"].thread_message_count(), 1);
        state.note_thread_message_deleted("10");
        assert_eq!(state.channels["10"].thread_message_count(), 0);

        state
            .apply(dispatch("THREAD_DELETE", json!({ "id": "11" })))
            .unwrap();
        assert!(!state.channels.contains_key("11"));
        state
            .apply(dispatch(
                "CHANNEL_DELETE",
                json!({ "id": "1", "spaceId": "50" }),
            ))
            .unwrap();
        assert!(!state.channels.contains_key("10"));
    }

    fn forum_message_json(message_id: &str, channel_id: &str) -> serde_json::Value {
        json!({
            "id": message_id, "channelId": channel_id, "content": "hello",
            "createdAt": "2026-12-13T10:00:00.000Z", "authorId": "7", "author": null,
            "repliedToId": null, "edited": false, "mentions": []
        })
    }

    fn forum_with_topic() -> ClientState {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "1", "type": 7, "position": 0, "spaceId": "50" }),
            ))
            .unwrap();
        let mut topic = thread_json("10", "1", true, false);
        topic["thread"]["appliedTagIds"] = json!(["100", "101"]);
        state.apply(dispatch("THREAD_CREATE", topic)).unwrap();
        state
    }

    #[test]
    fn forum_topics_keep_their_first_message_up_to_date() {
        let mut state = forum_with_topic();
        assert!(state.is_forum_post("10"));
        state
            .apply(dispatch("MESSAGE_CREATE", forum_message_json("10", "10")))
            .unwrap();
        state
            .apply(dispatch("MESSAGE_CREATE", forum_message_json("12", "10")))
            .unwrap();
        assert_eq!(
            state
                .forum_first_message("10")
                .map(|message| message.id.as_str()),
            Some("10")
        );
        state
            .apply(dispatch(
                "MESSAGE_REACTION_ADD",
                json!({
                    "channelId": "10", "messageId": "10", "userId": "8",
                    "emoji": { "type": "unicode", "value": "👍" }
                }),
            ))
            .unwrap();
        assert_eq!(
            state
                .forum_first_message("10")
                .map(|message| message.reactions.len()),
            Some(1)
        );
        state
            .apply(dispatch(
                "MESSAGE_DELETE",
                json!({ "id": "10", "channelId": "10" }),
            ))
            .unwrap();
        assert!(state.forum_first_message("10").is_none());
    }

    #[test]
    fn removed_forum_tags_are_pulled_from_topics() {
        let mut state = forum_with_topic();
        state.prune_forum_post_tags("1", &["101".to_owned()]);
        assert_eq!(
            state.channels.get("10").map(Channel::applied_tag_ids),
            Some(["101".to_owned()].as_slice())
        );
        assert!(state.channels.get("1").is_some_and(Channel::is_forum));
    }

    #[test]
    fn thread_updates_keep_the_joined_flag() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "THREAD_CREATE",
                thread_json("10", "1", true, false),
            ))
            .unwrap();
        let mut update = thread_json("10", "1", true, false);
        update["thread"].as_object_mut().unwrap().remove("joined");
        update["name"] = json!("Renamed");
        state.apply(dispatch("THREAD_UPDATE", update)).unwrap();
        assert!(state.channels["10"].thread_joined());
        assert_eq!(state.channels["10"].name.as_deref(), Some("Renamed"));
    }

    #[test]
    fn channels_flatten_like_electron_and_hide_collapsed_children() {
        let mut state = ClientState::default();
        for channel in [
            json!({ "id": "1", "type": 0, "position": 0, "spaceId": "50" }),
            json!({ "id": "2", "type": 2, "position": 1, "spaceId": "50" }),
            json!({ "id": "3", "type": 0, "position": 1, "spaceId": "50", "parentId": "2" }),
            json!({ "id": "4", "type": 0, "position": 0, "spaceId": "50", "parentId": "2" }),
            json!({ "id": "5", "type": 0, "position": 2, "spaceId": "50" }),
            json!({ "id": "6", "type": 0, "position": 0, "spaceId": "99" }),
        ] {
            state.apply(dispatch("CHANNEL_CREATE", channel)).unwrap();
        }
        let ids = |collapsed: &HashSet<String>, state: &ClientState| -> Vec<String> {
            state
                .flattened_space_channels("50", collapsed)
                .into_iter()
                .map(|channel| channel.id.clone())
                .collect()
        };
        assert_eq!(ids(&HashSet::new(), &state), ["1", "2", "4", "3", "5"]);
        let collapsed = HashSet::from(["2".to_owned()]);
        assert_eq!(ids(&collapsed, &state), ["1", "2", "5"]);
    }

    fn library_theme(theme_id: &str, status: &str) -> serde_json::Value {
        json!({
            "id": theme_id,
            "name": format!("Theme {theme_id}"),
            "type": "dark",
            "style": "normal",
            "authorId": "99",
            "status": status,
            "visibility": "public",
            "useCount": 4,
            "colors": {
                "common": { "white": "#ffffff", "black": "#000000" },
                "primary": "#ff0000",
                "neutral": "#808080",
                "background": "#000000",
                "surface": "#111111",
                "danger": "#ff0000",
                "warning": "#ffaa00",
                "info": "#0000ff",
                "success": "#00ff00"
            },
            "typography": {
                "colors": {
                    "primary": "#ffffff",
                    "secondary": "#dddddd",
                    "accent": "#bbbbbb",
                    "muted": "#999999"
                }
            }
        })
    }

    #[test]
    fn saved_themes_come_from_ready_and_follow_theme_updates() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "me" },
                    "spaces": [],
                    "channels": [],
                    "savedThemes": [library_theme("50", "active"), library_theme("60", "active")]
                }),
            ))
            .unwrap();
        assert!(state.is_theme_saved("50"));
        assert_eq!(state.saved_themes().len(), 2);
        assert_eq!(state.saved_themes()[0].use_count, Some(4));

        state
            .apply(dispatch("THEME_UPDATE", library_theme("60", "removed")))
            .unwrap();
        let saved: Vec<&str> = state
            .saved_themes()
            .into_iter()
            .map(|theme| theme.id.as_str())
            .collect();
        assert_eq!(saved, ["50"]);
        assert!(
            state
                .custom_themes
                .iter()
                .any(|theme| theme.id == "60" && theme.is_removed())
        );

        state.remove_saved_theme("50");
        assert!(state.saved_themes().is_empty());
        assert!(
            serde_json::to_value(&state.custom_themes[0])
                .unwrap()
                .get("status")
                .is_none()
        );
    }

    #[test]
    fn spaces_follow_saved_positions_then_the_rest() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "me" },
                    "spaces": [
                        { "id": "10", "name": "Alpha" },
                        { "id": "20", "name": "Beta" },
                        { "id": "30", "name": "Gamma" }
                    ],
                    "channels": [],
                    "settings": { "spacePositions": ["30", "10"] }
                }),
            ))
            .unwrap();
        let order = |state: &ClientState| -> Vec<String> {
            state
                .positioned_spaces()
                .into_iter()
                .map(|space| space.id.clone())
                .collect()
        };
        assert_eq!(order(&state), ["30", "10", "20"]);

        state
            .apply(dispatch(
                "USER_SETTINGS_UPDATE",
                json!({ "spacePositions": ["20", "30", "10"] }),
            ))
            .unwrap();
        assert_eq!(order(&state), ["20", "30", "10"]);

        assert_eq!(
            state.move_space(0, 2),
            Some(vec!["30".to_owned(), "10".to_owned(), "20".to_owned()])
        );
        assert_eq!(order(&state), ["30", "10", "20"]);
        assert_eq!(state.move_space(1, 1), None);
        assert_eq!(state.move_space(0, 3), None);

        state
            .apply(dispatch(
                "USER_SETTINGS_UPDATE",
                json!({ "spacePositions": ["20", "20", "30", "20", "10"] }),
            ))
            .unwrap();
        assert_eq!(order(&state), ["20", "30", "10"]);
        assert_eq!(
            state.move_space(0, 1),
            Some(vec!["30".to_owned(), "20".to_owned(), "10".to_owned()])
        );
    }

    #[test]
    fn the_changelog_watermark_only_moves_forward() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "alice", "accentColor": "#fff", "defaultAvatar": { "type": 0 } },
                    "spaces": [],
                    "channels": [],
                    "settings": { "lastSeenChangelogId": "20" }
                }),
            ))
            .unwrap();
        assert_eq!(state.last_seen_changelog_id(), Some("20"));
        state.mark_changelog_seen("10");
        assert_eq!(state.last_seen_changelog_id(), Some("20"));
        state
            .apply(dispatch(
                "USER_SETTINGS_UPDATE",
                json!({ "lastSeenChangelogId": "30" }),
            ))
            .unwrap();
        assert_eq!(state.last_seen_changelog_id(), Some("30"));
        state
            .apply(dispatch(
                "USER_SETTINGS_UPDATE",
                json!({ "lastSeenChangelogId": null }),
            ))
            .unwrap();
        assert_eq!(state.last_seen_changelog_id(), Some("30"));
    }

    #[test]
    fn finished_onboarding_never_reopens() {
        let mut state = ClientState::default();
        let ready = |step: serde_json::Value| {
            dispatch(
                "READY",
                json!({
                    "sessionId": "session",
                    "user": { "id": "1", "username": "alice", "accentColor": "#fff", "defaultAvatar": { "type": 0 } },
                    "spaces": [],
                    "channels": [],
                    "settings": { "onboardingStep": step }
                }),
            )
        };
        let update = |step: serde_json::Value| {
            dispatch("USER_SETTINGS_UPDATE", json!({ "onboardingStep": step }))
        };

        state.apply(ready(json!(null))).unwrap();
        assert!(!state.needs_onboarding());
        state.apply(update(json!("look"))).unwrap();
        assert!(!state.needs_onboarding());

        state.apply(ready(json!("verify"))).unwrap();
        assert_eq!(state.onboarding_step(), Some(OnboardingStep::Verify));
        state.apply(update(json!("look"))).unwrap();
        assert_eq!(state.onboarding_step(), Some(OnboardingStep::Look));
        state
            .apply(dispatch(
                "USER_SETTINGS_UPDATE",
                json!({ "reducedMotion": true }),
            ))
            .unwrap();
        assert_eq!(state.onboarding_step(), Some(OnboardingStep::Look));
        state.apply(update(json!(null))).unwrap();
        assert!(!state.needs_onboarding());
        state.apply(update(json!("privacy"))).unwrap();
        assert!(!state.needs_onboarding());
    }

    #[test]
    fn rail_shows_unread_direct_messages_except_open_muted_and_blocked() {
        let rail_ids = |state: &ClientState, open_channel_id: Option<&str>| -> Vec<String> {
            state
                .rail_direct_message_channels(open_channel_id)
                .into_iter()
                .map(|channel| channel.id.clone())
                .collect()
        };
        let mut state = state_with_dms();
        assert!(rail_ids(&state, None).is_empty());

        for (message_id, channel_id, author_id) in [("2001", "100", "2"), ("2002", "200", "3")] {
            state
                .apply(dispatch(
                    "MESSAGE_CREATE",
                    json!({ "id": message_id, "channelId": channel_id, "authorId": author_id }),
                ))
                .unwrap();
        }
        assert_eq!(rail_ids(&state, None), ["200", "100"]);
        assert_eq!(rail_ids(&state, Some("200")), ["100"]);

        state.read_states.get_mut("200").unwrap().notification_level =
            Some(NOTIFICATION_LEVEL_NOTHING);
        assert_eq!(rail_ids(&state, None), ["100"]);

        state
            .apply(dispatch(
                "RELATIONSHIP_CREATE",
                json!({
                    "id": "1", "userId": "1", "otherUserId": "2",
                    "type": mutualzz_protocol::RELATIONSHIP_BLOCKED
                }),
            ))
            .unwrap();
        assert!(rail_ids(&state, None).is_empty());

        state.read_states.get_mut("200").unwrap().notification_level = None;
        state.mark_channels_read(&["200".to_owned()]);
        assert!(rail_ids(&state, None).is_empty());
    }

    #[test]
    fn inbox_counts_split_unread_direct_messages_from_mentioned_channels() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "CHANNEL_CREATE",
                json!({ "id": "300", "type": 0, "position": 0, "spaceId": "50" }),
            ))
            .unwrap();
        let unread_before = state.unread_direct_message_count();

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "2001", "channelId": "300", "authorId": "2", "mentions": [{ "type": "everyone" }] }),
            ))
            .unwrap();
        assert_eq!(state.mentioned_channel_count(), 1);
        assert_eq!(state.unread_direct_message_count(), unread_before);

        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "2002", "channelId": "100", "authorId": "2" }),
            ))
            .unwrap();
        assert!(state.channel_unread(&state.channels["100"]).is_unread);
        assert!(state.unread_direct_message_count() >= 1);
        assert_eq!(state.mentioned_channel_count(), 1);
    }

    #[test]
    fn notification_levels_follow_the_shared_resolver() {
        let now = chrono::Utc::now();
        let future = (now + chrono::Duration::hours(1)).to_rfc3339();
        let past = (now - chrono::Duration::hours(1)).to_rfc3339();
        let space = |level: u8, muted_until: Option<String>| SpaceNotificationSettings {
            space_id: "1".to_owned(),
            level: Some(level),
            muted_until,
            suppress_everyone: false,
            suppress_roles: false,
        };
        let channel = |level: Option<u8>, muted_until: Option<String>| ReadState {
            notification_level: level,
            muted_until,
            ..ReadState::default()
        };
        assert_eq!(
            resolve_effective_notification_level(None, None, None, now),
            DEFAULT_NOTIFICATION_LEVEL
        );
        assert_eq!(
            resolve_effective_notification_level(
                Some(&space(NOTIFICATION_LEVEL_ALL, Some(future.clone()))),
                None,
                Some(&channel(Some(NOTIFICATION_LEVEL_ALL), None)),
                now
            ),
            NOTIFICATION_LEVEL_ALL
        );
        assert_eq!(
            resolve_effective_notification_level(
                Some(&space(NOTIFICATION_LEVEL_ALL, Some(future.clone()))),
                None,
                None,
                now
            ),
            NOTIFICATION_LEVEL_NOTHING
        );
        assert_eq!(
            resolve_effective_notification_level(
                Some(&space(NOTIFICATION_LEVEL_ALL, Some(past))),
                None,
                Some(&channel(None, Some(future))),
                now
            ),
            NOTIFICATION_LEVEL_NOTHING
        );
        assert_eq!(
            resolve_effective_notification_level(None, Some(NOTIFICATION_LEVEL_ALL), None, now),
            NOTIFICATION_LEVEL_ALL
        );
        assert_eq!(
            resolve_effective_notification_level(
                Some(&space(NOTIFICATION_LEVEL_MENTIONS, None)),
                Some(NOTIFICATION_LEVEL_ALL),
                None,
                now
            ),
            NOTIFICATION_LEVEL_MENTIONS
        );
    }

    #[test]
    fn read_state_updates_merge_like_the_shared_store() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "READ_STATE_UPDATE",
                json!({ "id": "100", "lastAckedId": "50", "mentionCount": 3, "type": 0, "flags": "1", "notificationLevel": 2, "mutedUntil": null }),
            ))
            .unwrap();
        let read_state = &state.read_states["100"];
        assert!(read_state.is_muted());
        assert_eq!(
            read_state.notification_level,
            Some(NOTIFICATION_LEVEL_NOTHING)
        );
        assert_eq!(read_state.mention_count, 3);
        let summary = state.channel_unread(&state.channels["100"]);
        assert!(summary.notification_muted);
        assert_eq!(summary.display_mention_count, 0);
        state
            .apply(dispatch(
                "SPACE_NOTIFICATION_SETTINGS_UPDATE",
                json!({ "spaceId": "50", "level": 0, "mutedUntil": null, "suppressEveryone": true, "suppressRoles": false }),
            ))
            .unwrap();
        assert!(state.space_notification_settings["50"].suppress_everyone);
    }

    #[test]
    fn role_mentions_count_only_for_roles_you_have() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "SPACE_CREATE",
                json!({
                    "id": "60", "name": "space", "icon": null, "ownerId": "9",
                    "channels": [{ "id": "400", "type": 0, "position": 0, "spaceId": "60" }],
                    "members": [{ "userId": "1", "roles": [{ "roleId": "70" }] }]
                }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "3001", "channelId": "400", "authorId": "2", "createdAt": "2026-11-19T12:00:00Z", "edited": false, "mentions": [{ "type": "role", "id": "71" }] }),
            ))
            .unwrap();
        assert_eq!(
            state.channel_unread(&state.channels["400"]).mention_count,
            0
        );
        assert!(!state.last_mention_messages.contains_key("400"));
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "3002", "channelId": "400", "authorId": "2", "createdAt": "2026-11-19T12:00:00Z", "edited": false, "mentions": [{ "type": "role", "id": "70" }] }),
            ))
            .unwrap();
        assert_eq!(
            state.channel_unread(&state.channels["400"]).mention_count,
            1
        );
        assert_eq!(state.last_mention_messages["400"].id, "3002");
    }

    #[test]
    fn mentions_and_direct_messages_queue_notifications() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({
                    "id": "800", "channelId": "100", "authorId": "2",
                    "author": { "id": "2", "username": "alice", "globalName": "Alice" },
                    "content": "  hey there  "
                }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "801", "channelId": "100", "authorId": "1", "content": "mine" }),
            ))
            .unwrap();

        let notifications = state.take_notifications();
        assert_eq!(notifications.len(), 1);
        assert_eq!(notifications[0].channel_id, "100");
        assert_eq!(notifications[0].message_id, "800");
        assert_eq!(notifications[0].content, "  hey there  ");
        assert_eq!(
            notifications[0]
                .author
                .as_ref()
                .map(|author| author.display_name()),
            Some("Alice")
        );
        assert!(state.take_notifications().is_empty());
    }

    #[test]
    fn do_not_disturb_counts_mentions_without_queueing_notifications() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "PRESENCE_UPDATE",
                json!({
                    "userId": "1",
                    "presence": { "status": "dnd", "activities": [] }
                }),
            ))
            .unwrap();
        state
            .apply(dispatch(
                "MESSAGE_CREATE",
                json!({ "id": "800", "channelId": "100", "authorId": "2", "content": "hi" }),
            ))
            .unwrap();

        assert!(state.take_notifications().is_empty());
        assert_eq!(state.read_states["100"].mention_count, 1);
    }

    #[test]
    fn relationships_follow_ready_and_gateway_events() {
        let mut state = ClientState::default();
        state
            .apply(dispatch(
                "READY",
                json!({
                    "sessionId": "s",
                    "user": { "id": "1", "username": "me" },
                    "spaces": [],
                    "channels": [],
                    "relationships": [
                        { "id": "r1", "userId": "1", "otherUserId": "2", "type": 0 },
                        { "id": "r2", "userId": "1", "otherUserId": "3", "type": 2 }
                    ],
                    "users": [
                        { "id": "2", "username": "alice" },
                        { "id": "3", "username": "bob" }
                    ],
                    "mergedPresences": { "2": { "status": "online", "activities": [] } }
                }),
            ))
            .unwrap();
        assert_eq!(state.friends().len(), 1);
        assert_eq!(state.online_friends().len(), 1);
        assert_eq!(state.incoming_requests().len(), 1);
        assert_eq!(
            state
                .relationship_user(state.incoming_requests()[0])
                .map(|user| user.username.as_str()),
            Some("bob")
        );

        state
            .apply(dispatch(
                "RELATIONSHIP_UPDATE",
                json!({ "id": "r2", "userId": "1", "otherUserId": "3", "type": 0 }),
            ))
            .unwrap();
        assert_eq!(state.friends().len(), 2);
        assert!(state.incoming_requests().is_empty());

        state
            .apply(dispatch(
                "RELATIONSHIP_DELETE",
                json!({ "userId": "1", "otherUserId": "2" }),
            ))
            .unwrap();
        assert_eq!(state.friends().len(), 1);
    }

    #[test]
    fn ack_from_another_session_clears_the_channel() {
        let mut state = state_with_dms();
        for channel_id in ["100", "200"] {
            state
                .read_states
                .insert(channel_id.to_owned(), ReadState::default());
        }
        assert!(state.channel_unread(&state.channels["200"]).is_unread);
        state
            .apply(dispatch(
                "MESSAGE_ACK",
                json!({ "channelId": "200", "lastAckedId": "900", "mentionCount": 0, "type": 0 }),
            ))
            .unwrap();
        assert_eq!(
            state.channel_unread(&state.channels["200"]),
            UnreadSummary::default()
        );
        let all = state.combined_unread(state.direct_message_channels());
        assert!(all.is_unread);
    }

    #[test]
    fn channel_update_without_recipients_keeps_them() {
        let mut state = state_with_dms();
        state
            .apply(dispatch(
                "CHANNEL_UPDATE",
                json!({ "id": "100", "type": 3, "position": 0 }),
            ))
            .unwrap();
        assert_eq!(state.channel_label(&state.channels["100"]), "@ Alice");

        state
            .apply(dispatch("CHANNEL_DELETE", json!({ "id": "100" })))
            .unwrap();
        assert!(!state.channels.contains_key("100"));
    }
}
