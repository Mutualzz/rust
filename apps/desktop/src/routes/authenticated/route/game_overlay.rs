use std::collections::HashMap;

use gpui::{App, Context, Entity, Global, Task};
use gpui_tokio::Tokio;
use mutualzz_client::markdown::{MarkdownBlock, MarkdownInline, MentionKind, parse_markdown};
use mutualzz_client::permissions::{
    PERMISSION_READ_MESSAGE_HISTORY, PERMISSION_SEND_MESSAGES, PERMISSION_VIEW_CHANNEL,
};
use mutualzz_client::timestamp_text::absolute_timestamp;
use mutualzz_client::{
    ChannelMessages, ClientState, KnownSpaceMember, MessageEvent, RestClient,
    markdown::TimestampStyle,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{Channel, ChannelType, Message, User};

use super::ChatView;
use crate::components::channel::channel_name::channel_name_plain;
use crate::main_process::overlay;
use crate::overlay::types::{
    OverlayChatMessage, OverlayChatSnapshot, OverlayToast, OverlayVoiceControls,
    OverlayVoiceMember, OverlayVoiceSnapshot,
};
use crate::stores::app_store::AppStore;

const MAX_CHAT_MESSAGES: usize = 30;

#[derive(Default)]
struct OverlayChatFeed {
    channel_id: Option<String>,
    messages: Option<ChannelMessages>,
    load_task: Option<Task<()>>,
}

impl Global for OverlayChatFeed {}

#[derive(Clone)]
struct VoiceRosterMember {
    user_id: String,
    name: String,
    user: Option<User>,
    member_avatar: Option<String>,
}

#[derive(Clone, Default)]
struct VoiceRoster {
    channel_id: Option<String>,
    channel_name: Option<String>,
    members: Vec<VoiceRosterMember>,
}

pub(super) fn install_game_overlay(
    state: &Entity<ClientState>,
    rest: RestClient,
    cx: &mut Context<ChatView>,
) {
    overlay::install(cx.weak_entity(), rest.clone(), cx);
    cx.set_global(OverlayChatFeed::default());
    let initial_voice = game_overlay_voice_snapshot(state.read(cx), cx);
    let mut previous_roster = voice_roster(state.read(cx), &initial_voice);
    overlay::set_voice(initial_voice, cx);
    sync_overlay_chat(state, &rest, cx);
    let observed_rest = rest.clone();
    cx.observe(state, move |_chat, state, cx| {
        let voice = game_overlay_voice_snapshot(state.read(cx), cx);
        let roster = voice_roster(state.read(cx), &voice);
        let own_user_id = state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone());
        announce_voice_activity(own_user_id, &previous_roster, &roster, cx);
        previous_roster = roster;
        overlay::set_voice(voice, cx);
        sync_overlay_chat(&state, &observed_rest, cx);
    })
    .detach();
    cx.observe(state, |chat, _state, cx| chat.sync_global_push_to_talk(cx))
        .detach();
    let playback_state = state.clone();
    cx.observe_global::<crate::stores::sound_store::SoundboardPlayback>(move |_chat, cx| {
        let voice = game_overlay_voice_snapshot(playback_state.read(cx), cx);
        overlay::set_voice(voice, cx);
    })
    .detach();
    cx.observe_global::<crate::stores::account_settings_store::AccountSettingsStore>(|chat, cx| {
        chat.sync_global_push_to_talk(cx)
    })
    .detach();
    let settings_state = state.clone();
    cx.observe_global::<AppStore>(move |_chat, cx| {
        sync_overlay_chat(&settings_state, &rest, cx);
    })
    .detach();
    cx.on_release(|_chat, cx| {
        crate::main_process::global_push_to_talk::stop_watching(cx);
        overlay::set_voice(OverlayVoiceSnapshot::default(), cx);
        overlay::set_chat_snapshot(OverlayChatSnapshot::default(), cx);
        cx.remove_global::<OverlayChatFeed>();
    })
    .detach();
}

pub(super) fn apply_overlay_message_event(
    event: &MessageEvent,
    state: &Entity<ClientState>,
    cx: &mut App,
) {
    let Some(feed) = cx.try_global::<OverlayChatFeed>() else {
        return;
    };
    if feed.channel_id.as_deref() != Some(event.channel_id()) {
        return;
    }
    let copied = match event {
        MessageEvent::Created(message) => MessageEvent::Created(message.clone()),
        MessageEvent::Updated(message) => MessageEvent::Updated(message.clone()),
        MessageEvent::Deleted(payload) => MessageEvent::Deleted(payload.clone()),
        _ => return,
    };
    let current_user_id = state
        .read(cx)
        .current_user
        .as_ref()
        .map(|user| user.id.clone());
    if let Some(messages) = cx.global_mut::<OverlayChatFeed>().messages.as_mut() {
        messages.apply(copied, current_user_id.as_deref());
    }
    let snapshot = overlay_chat_snapshot(state.read(cx), cx);
    overlay::set_chat_snapshot(snapshot, cx);
}

fn voice_roster(state: &ClientState, voice: &OverlayVoiceSnapshot) -> VoiceRoster {
    VoiceRoster {
        channel_id: state.voice.current_channel_id().map(str::to_owned),
        channel_name: voice.channel_name.clone(),
        members: voice
            .members
            .iter()
            .map(|member| VoiceRosterMember {
                user_id: member.user_id.clone(),
                name: member.name.clone(),
                user: member.user.clone(),
                member_avatar: member.member_avatar.clone(),
            })
            .collect(),
    }
}

fn announce_voice_activity(
    own_user_id: Option<String>,
    previous: &VoiceRoster,
    roster: &VoiceRoster,
    cx: &mut App,
) {
    let Some(channel_id) = roster.channel_id.clone() else {
        return;
    };
    let was_in_call = previous
        .members
        .iter()
        .any(|member| Some(&member.user_id) == own_user_id.as_ref());
    if previous.channel_id.as_deref() != Some(channel_id.as_str()) || !was_in_call {
        return;
    }
    if !cx
        .global::<AppStore>()
        .overlay_settings
        .voice_activity_toasts
    {
        return;
    }
    let contains = |members: &[VoiceRosterMember], user_id: &str| {
        members.iter().any(|member| member.user_id == user_id)
    };
    let joined = roster
        .members
        .iter()
        .filter(|member| !contains(&previous.members, &member.user_id))
        .map(|member| (member, "chat:toast.joinedVoice"));
    let left = previous
        .members
        .iter()
        .filter(|member| !contains(&roster.members, &member.user_id))
        .map(|member| (member, "chat:toast.leftVoice"));
    let changes: Vec<_> = joined.chain(left).collect();
    let now_millis = chrono::Utc::now().timestamp_millis();
    for (member, key) in changes {
        if Some(&member.user_id) == own_user_id.as_ref() {
            continue;
        }
        overlay::push_toast(
            OverlayToast {
                id: format!("voice-{}-{now_millis}", member.user_id),
                author: member.user.clone(),
                member_avatar: member.member_avatar.clone(),
                author_name: member.name.clone(),
                location: roster.channel_name.clone(),
                body: t(key),
                channel_id: channel_id.clone(),
                message_id: None,
                leaving: false,
            },
            cx,
        );
    }
}

fn resolve_overlay_chat_channel<'a>(state: &'a ClientState, cx: &App) -> Option<&'a Channel> {
    let pinned = cx
        .global::<AppStore>()
        .overlay_settings
        .chat_channel_id
        .as_deref()
        .and_then(|channel_id| state.channels.get(channel_id));
    if pinned.is_some() {
        return pinned;
    }
    state
        .voice
        .current_channel_id()
        .and_then(|channel_id| state.channels.get(channel_id))
        .filter(|channel| matches!(channel.channel_type, ChannelType::Text | ChannelType::Voice))
}

fn overlay_channel_name(channel: &Channel) -> Option<String> {
    match channel.space_id {
        Some(_) => Some(channel_name_plain(
            channel.name.as_deref().unwrap_or_default(),
        ))
        .filter(|name| !name.is_empty()),
        None => channel
            .name
            .clone()
            .filter(|name| !name.is_empty())
            .or_else(|| {
                let names: Vec<String> = channel
                    .recipients
                    .iter()
                    .flatten()
                    .map(|recipient| recipient.display_name().to_owned())
                    .collect();
                (!names.is_empty()).then(|| names.join(", "))
            }),
    }
}

fn can_send_in_channel(state: &ClientState, channel: &Channel) -> bool {
    match channel.channel_type {
        ChannelType::Dm => !channel
            .recipients
            .iter()
            .flatten()
            .any(|recipient| recipient.has_flag(mutualzz_protocol::USER_FLAG_SYSTEM)),
        ChannelType::GroupDm => true,
        _ => {
            state.has_channel_permission(&channel.id, PERMISSION_VIEW_CHANNEL)
                && state.has_channel_permission(&channel.id, PERMISSION_SEND_MESSAGES)
        }
    }
}

fn can_read_history(state: &ClientState, channel: &Channel) -> bool {
    channel.space_id.is_none()
        || state.has_channel_permission(&channel.id, PERMISSION_READ_MESSAGE_HISTORY)
}

fn sync_overlay_chat(state: &Entity<ClientState>, rest: &RestClient, cx: &mut App) {
    if !cx.has_global::<OverlayChatFeed>() {
        return;
    }
    let target = overlay::is_enabled(cx)
        .then(|| resolve_overlay_chat_channel(state.read(cx), cx))
        .flatten()
        .map(|channel| {
            (
                channel.id.clone(),
                can_read_history(state.read(cx), channel),
            )
        });
    let target_id = target
        .as_ref()
        .map(|(channel_id, _readable)| channel_id.clone());
    if cx.global::<OverlayChatFeed>().channel_id != target_id {
        let feed = cx.global_mut::<OverlayChatFeed>();
        feed.channel_id = target_id;
        feed.messages = None;
        feed.load_task = None;
        if let Some((channel_id, readable)) = target {
            load_overlay_chat(channel_id, readable, state.clone(), rest.clone(), cx);
        }
    }
    let snapshot = overlay_chat_snapshot(state.read(cx), cx);
    overlay::set_chat_snapshot(snapshot, cx);
}

fn load_overlay_chat(
    channel_id: String,
    readable: bool,
    state: Entity<ClientState>,
    rest: RestClient,
    cx: &mut App,
) {
    if !readable {
        let mut messages = ChannelMessages::new(channel_id);
        messages.load_history(Vec::new());
        cx.global_mut::<OverlayChatFeed>().messages = Some(messages);
        return;
    }
    let fetch_channel_id = channel_id.clone();
    let fetch = Tokio::spawn_result(cx, async move {
        rest.channel_messages(&fetch_channel_id, None).await
    });
    let task = cx.spawn(async move |cx| {
        let Ok(history) = fetch.await else {
            return;
        };
        cx.update(|cx| {
            let Some(feed) = cx.try_global::<OverlayChatFeed>() else {
                return;
            };
            if feed.channel_id.as_deref() != Some(channel_id.as_str()) {
                return;
            }
            let mut messages = ChannelMessages::new(channel_id);
            messages.load_history(history);
            cx.global_mut::<OverlayChatFeed>().messages = Some(messages);
            let snapshot = overlay_chat_snapshot(state.read(cx), cx);
            overlay::set_chat_snapshot(snapshot, cx);
        });
    });
    cx.global_mut::<OverlayChatFeed>().load_task = Some(task);
}

fn mentioned_user_ids(blocks: &[MarkdownBlock], into: &mut Vec<String>) {
    MarkdownBlock::visit_inlines(blocks, &mut |inline| {
        if let MarkdownInline::Mention {
            kind: MentionKind::User,
            id,
        } = inline
            && !into.contains(id)
        {
            into.push(id.clone());
        }
    });
}

fn overlay_chat_snapshot(state: &ClientState, cx: &App) -> OverlayChatSnapshot {
    let Some(feed) = cx.try_global::<OverlayChatFeed>() else {
        return OverlayChatSnapshot::default();
    };
    let Some(channel) = feed
        .channel_id
        .as_deref()
        .and_then(|channel_id| state.channels.get(channel_id))
    else {
        return OverlayChatSnapshot::default();
    };
    let channel_name = overlay_channel_name(channel);
    let space_id = channel.space_id.as_deref();
    let space =
        space_id.and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id));
    let known_members = space_id
        .map(|space_id| state.known_space_members(space_id))
        .unwrap_or_default();
    let blocked_user_ids = state.blocked_user_ids();
    let source: Vec<&Message> = feed
        .messages
        .as_ref()
        .map(|messages| {
            messages
                .messages()
                .iter()
                .filter(|message| {
                    message
                        .author_id
                        .as_ref()
                        .is_none_or(|author_id| !blocked_user_ids.contains(author_id))
                })
                .collect()
        })
        .unwrap_or_default();
    let start = source.len().saturating_sub(MAX_CHAT_MESSAGES);
    let known_member = |user_id: &str| {
        known_members
            .iter()
            .find(|member| member.user_id == user_id)
    };
    let lookup_user = |user_id: &str| {
        known_member(user_id)
            .and_then(|member| member.user.clone())
            .or_else(|| state.users.get(user_id).cloned())
            .or_else(|| state.current_user.clone().filter(|user| user.id == user_id))
    };

    let mut mentioned = Vec::new();
    let messages: Vec<OverlayChatMessage> = source[start..]
        .iter()
        .map(|message| {
            let author_id = message.author_id.clone().unwrap_or_default();
            let member = known_member(&author_id);
            let author = message.author.clone().or_else(|| lookup_user(&author_id));
            let author_name = member
                .map(KnownSpaceMember::display_name)
                .or_else(|| author.as_ref().map(|user| user.display_name().to_owned()))
                .unwrap_or_default();
            let author_color = member.zip(space).and_then(|(member, space)| {
                mutualzz_client::highest_role(space, member.role_ids.iter().map(String::as_str))?
                    .color
                    .clone()
            });
            let member_avatar = space_id
                .and_then(|space_id| state.known_member_avatar(space_id, &author_id))
                .map(str::to_owned);
            let content = message.content.clone().unwrap_or_default();
            if !content.is_empty() {
                mentioned_user_ids(&parse_markdown(&content), &mut mentioned);
            }
            let created_at_ms = chrono::DateTime::parse_from_rfc3339(&message.created_at)
                .map(|time| time.timestamp_millis())
                .unwrap_or_default();
            OverlayChatMessage {
                id: message.id.clone(),
                author_id,
                author,
                member_avatar,
                author_name,
                author_color,
                created_at_ms,
                time: absolute_timestamp(created_at_ms.div_euclid(1000), TimestampStyle::ShortTime)
                    .unwrap_or_default(),
                content,
                has_attachments: !message.attachments.is_empty(),
            }
        })
        .collect();

    let mut users = HashMap::new();
    let mut member_names = HashMap::new();
    for user_id in mentioned {
        if let Some(member) = known_member(&user_id) {
            member_names.insert(user_id.clone(), member.display_name());
        }
        if let Some(user) = lookup_user(&user_id) {
            users.insert(user_id, user);
        }
    }

    OverlayChatSnapshot {
        channel_id: Some(channel.id.clone()),
        placeholder: channel_name
            .as_deref()
            .map(|channel_name| {
                t_args(
                    "chat:overlay.messagePlaceholder",
                    &[("channel", &channel_name)],
                )
            })
            .unwrap_or_default(),
        channel_name,
        can_send: can_send_in_channel(state, channel),
        messages,
        users,
        member_names,
        roles: state.roles_for_channel(&channel.id).to_vec(),
    }
}

fn game_overlay_voice_snapshot(state: &ClientState, cx: &App) -> OverlayVoiceSnapshot {
    let voice = &state.voice;
    let Some(channel_id) = voice.current_channel_id() else {
        return OverlayVoiceSnapshot::default();
    };
    let channel = state.channels.get(channel_id);
    let space_id = channel.and_then(|channel| channel.space_id.as_deref());
    let channel_name = channel.and_then(|channel| match space_id {
        Some(_) => Some(channel_name_plain(
            channel.name.as_deref().unwrap_or_default(),
        ))
        .filter(|name| !name.is_empty()),
        None => channel.name.clone(),
    });
    let known_members = space_id
        .map(|space_id| state.known_space_members(space_id))
        .unwrap_or_default();
    let space =
        space_id.and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id));
    let own_user_id = state.current_user.as_ref().map(|user| user.id.as_str());

    let members = state
        .voice_states
        .by_channel(channel_id)
        .into_iter()
        .map(|voice_state| {
            let is_self = own_user_id == Some(voice_state.user_id.as_str());
            let known = known_members
                .iter()
                .find(|member| member.user_id == voice_state.user_id);
            let user = known
                .and_then(|member| member.user.clone())
                .or_else(|| state.users.get(&voice_state.user_id).cloned());
            let name = known
                .map(KnownSpaceMember::display_name)
                .or_else(|| user.as_ref().map(|user| user.display_name().to_owned()))
                .unwrap_or_default();
            let name_color = known.zip(space).and_then(|(member, space)| {
                mutualzz_client::highest_role(space, member.role_ids.iter().map(String::as_str))?
                    .color
                    .clone()
            });
            let member_avatar = space_id
                .and_then(|space_id| state.known_member_avatar(space_id, &voice_state.user_id))
                .map(str::to_owned);
            OverlayVoiceMember {
                user_id: voice_state.user_id.clone(),
                user,
                member_avatar,
                name,
                name_color,
                speaking: voice.is_user_speaking(&voice_state.user_id)
                    && !(is_self && voice.effective_self_mute())
                    || crate::stores::sound_store::is_user_playing_sound(&voice_state.user_id, cx),
                self_muted: if is_self {
                    voice.self_mute
                } else {
                    voice_state.self_mute
                },
                self_deafened: if is_self {
                    voice.self_deaf
                } else {
                    voice_state.self_deaf
                },
                space_muted: voice_state.space_mute,
                space_deafened: voice_state.space_deaf,
            }
        })
        .collect();

    OverlayVoiceSnapshot {
        channel_name,
        members,
        controls: OverlayVoiceControls {
            muted: voice.effective_self_mute(),
            deafened: voice.effective_self_deaf(),
            space_muted: voice.space_mute,
            space_deafened: voice.space_deaf,
            push_to_talk_active: voice.push_to_talk_active,
        },
    }
}
