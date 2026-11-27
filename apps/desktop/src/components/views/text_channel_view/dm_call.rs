use std::collections::HashSet;
use std::rc::Rc;

use gpui::{Context, WeakEntity, Window};
use mutualzz_client::voice::{VoiceConnectionStatus, format_voice_elapsed};
use mutualzz_i18n::t;
use mutualzz_protocol::{CallStatus, User};

use super::MessagePane;
use crate::components::channel::channel_list::{VoiceClock, now_millis};
use crate::components::dm_channel::DmViewData;
use crate::components::dm_channel::dm_call_view::{
    DmCallActions, DmCallParticipant, DmCallRinging, DmCallViewData, DmScreenTile,
};
use crate::components::dm_channel::dm_channel_header::{DmCallHeader, DmHeaderAction};
use crate::routes::authenticated::ChatView;

fn chat_action(
    chat: &WeakEntity<ChatView>,
    channel_id: &str,
    run: fn(&mut ChatView, &str, &mut Context<ChatView>),
) -> DmHeaderAction {
    let chat = chat.clone();
    let channel_id = channel_id.to_owned();
    Rc::new(move |_window, cx| {
        let _ = chat.update(cx, |chat, cx| run(chat, &channel_id, cx));
    })
}

impl MessagePane {
    pub(super) fn dm_call_parts(
        &mut self,
        data: &DmViewData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (DmCallHeader, Option<DmCallViewData>) {
        let channel_id = self.channel_id.clone();
        let state = self.client_state.read(cx);
        let self_id = state.current_user.as_ref().map(|user| user.id.clone());
        let call_active = state.calls.is_active(&channel_id);
        let in_this_call = state.voice.current_channel_id() == Some(channel_id.as_str())
            && state.voice.status != VoiceConnectionStatus::Idle;
        let ringing_for_me = self_id
            .as_deref()
            .is_some_and(|self_id| state.calls.is_ringing_for_me(&channel_id, self_id));
        let outgoing = self_id
            .as_deref()
            .is_some_and(|self_id| state.calls.is_outgoing(&channel_id, self_id));
        let voice_states = state.voice_states.by_channel(&channel_id);
        let header_participants = voice_states.len();

        let signal = (call_active, ringing_for_me, outgoing);
        if signal != self.dm_call_signal {
            if call_active || ringing_for_me || outgoing {
                self.dm_call_expanded = true;
            }
            self.dm_call_signal = signal;
        }

        let chat = self.chat_view.clone();
        let header_toggle = cx.weak_entity();
        let header_chat = chat.clone();
        let header_channel = channel_id.clone();
        let header = DmCallHeader {
            call_active,
            in_this_call,
            ringing_for_me,
            outgoing,
            participant_count: header_participants,
            expanded: self.dm_call_expanded,
            on_toggle_expanded: Rc::new(move |_window, cx| {
                let _ = header_toggle.update(cx, |pane, cx| {
                    pane.dm_call_expanded = !pane.dm_call_expanded;
                    cx.notify();
                });
            }),
            on_call: Rc::new(move |silent, _window, cx| {
                if in_this_call {
                    return;
                }
                let _ = header_chat.update(cx, |chat, cx| {
                    if ringing_for_me {
                        chat.accept_call(&header_channel, cx);
                    } else if call_active {
                        chat.join_voice(None, header_channel.clone(), cx);
                    } else {
                        chat.start_dm_call(&header_channel, silent, cx);
                    }
                });
            }),
        };

        let state = self.client_state.read(cx);
        let Some(call) = state
            .calls
            .get(&channel_id)
            .filter(|call| call.status != CallStatus::Ended && self.dm_call_expanded)
            .cloned()
        else {
            return (header, None);
        };
        let user = |user_id: &str| state.users.get(user_id).cloned();
        let name_of = |user: Option<&User>| {
            user.map(|user| user.display_name().to_owned())
                .unwrap_or_else(|| t("chat:deletedUser"))
        };
        let effective_self_mute = state.voice.effective_self_mute();
        let chat_entity = self.chat_view.upgrade();
        let participant = |user_id: &str, display_name: String| {
            let is_self = self_id.as_deref() == Some(user_id);
            let camera_feed = if is_self {
                chat_entity
                    .as_ref()
                    .and_then(|chat| chat.read(cx).local_camera_preview())
            } else {
                state
                    .voice
                    .video
                    .camera_producer(user_id)
                    .zip(chat_entity.as_ref())
                    .and_then(|(producer_id, chat)| chat.read(cx).video_feed(producer_id))
            };
            DmCallParticipant {
                user_id: user_id.to_owned(),
                user: user(user_id),
                display_name,
                is_self,
                camera_feed,
                camera_orientation: state.voice.video.camera_orientation(user_id),
                mobile_client: state
                    .voice_states
                    .get(user_id)
                    .is_some_and(|voice_state| voice_state.client.as_deref() == Some("mobile")),
                speaking: state.voice.is_user_speaking(user_id)
                    && !(is_self && effective_self_mute),
                muted: if is_self {
                    effective_self_mute
                } else {
                    state
                        .voice_states
                        .get(user_id)
                        .is_some_and(|voice_state| voice_state.self_mute)
                },
            }
        };

        let ringing_peer = call
            .ringing
            .iter()
            .find(|id| Some(id.as_str()) != self_id.as_deref())
            .and_then(|id| user(id));
        let initiator = user(&call.initiator_id);
        let first_recipient = data
            .all_recipients
            .iter()
            .find(|recipient| Some(recipient.id.as_str()) != self_id.as_deref())
            .cloned();
        let stage_user = if ringing_for_me {
            initiator
                .clone()
                .or_else(|| data.recipient.clone())
                .or_else(|| ringing_peer.clone())
        } else if outgoing {
            if data.is_group {
                first_recipient.or_else(|| ringing_peer.clone())
            } else {
                data.recipient.clone().or_else(|| ringing_peer.clone())
            }
        } else {
            initiator
        };
        let stage_name = match stage_user.as_ref() {
            Some(user) => user.display_name().to_owned(),
            None if data.is_group => state
                .channels
                .get(&channel_id)
                .and_then(|channel| channel.name.clone())
                .unwrap_or_else(|| t("chat:deletedUser")),
            None => t("chat:deletedUser"),
        };

        let voice_user_ids: HashSet<&str> = voice_states
            .iter()
            .map(|voice_state| voice_state.user_id.as_str())
            .collect();
        let participants: Vec<DmCallParticipant> = voice_states
            .iter()
            .map(|voice_state| {
                let display_name = name_of(state.users.get(&voice_state.user_id));
                participant(&voice_state.user_id, display_name)
            })
            .collect();
        let ringing_targets: Vec<DmCallRinging> = call
            .ringing
            .iter()
            .filter(|id| {
                Some(id.as_str()) != self_id.as_deref() && !voice_user_ids.contains(id.as_str())
            })
            .map(|id| {
                let target = user(id);
                DmCallRinging {
                    user_id: id.clone(),
                    display_name: name_of(target.as_ref()),
                    user: target,
                }
            })
            .collect();
        let screen_tiles: Vec<DmScreenTile> = voice_states
            .iter()
            .filter_map(|voice_state| {
                let user_id = voice_state.user_id.as_str();
                let is_self = self_id.as_deref() == Some(user_id);
                let video = &state.voice.video;
                let sharing = if is_self {
                    state.voice.screen_share_enabled
                } else {
                    video.is_remote_screen_sharing(user_id)
                };
                if !sharing {
                    return None;
                }
                let feed = (is_self || video.is_watching(user_id))
                    .then(|| video.screen_producer(user_id))
                    .flatten()
                    .zip(chat_entity.as_ref())
                    .and_then(|(producer_id, chat)| chat.read(cx).video_feed(producer_id));
                Some(DmScreenTile {
                    user_id: user_id.to_owned(),
                    display_name: name_of(state.users.get(user_id)),
                    is_self,
                    feed,
                })
            })
            .collect();
        let pending_self = self_id
            .as_deref()
            .filter(|self_id| outgoing && !voice_user_ids.contains(self_id))
            .map(|self_id| {
                let display_name = name_of(state.current_user.as_ref());
                participant(self_id, display_name)
            });

        let joined_at = state
            .voice_states
            .get(self_id.as_deref().unwrap_or_default())
            .filter(|voice_state| {
                in_this_call && voice_state.channel_id.as_deref() == Some(channel_id.as_str())
            })
            .and_then(|voice_state| voice_state.joined_at);
        let connecting = in_this_call && state.voice.status == VoiceConnectionStatus::Connecting;
        let self_mute = state.voice.self_mute;
        let camera_enabled = state.voice.camera_enabled;
        let screen_share_enabled = state.voice.screen_share_enabled;
        let rest = self.rest.clone();
        let elapsed = joined_at.map(|joined_at| {
            let clock =
                window.use_keyed_state("dm-call-clock", cx, |_window, cx| VoiceClock::new(cx));
            clock.read(cx);
            format_voice_elapsed(now_millis() - joined_at)
        });

        let view = DmCallViewData {
            channel_id: channel_id.clone(),
            ringing_for_me,
            outgoing,
            in_this_call,
            connecting,
            self_mute,
            camera_enabled,
            screen_share_enabled,
            elapsed,
            stage_user,
            stage_name,
            pending_self,
            participants,
            ringing_targets,
            screen_tiles,
            rest,
            actions: DmCallActions {
                on_accept: chat_action(&chat, &channel_id, |chat, channel_id, cx| {
                    chat.accept_call(channel_id, cx)
                }),
                on_decline: chat_action(&chat, &channel_id, |chat, channel_id, cx| {
                    chat.decline_call(channel_id, cx)
                }),
                on_toggle_mute: chat_action(&chat, &channel_id, |chat, _channel_id, cx| {
                    chat.toggle_voice_mute(cx)
                }),
                on_toggle_camera: chat_action(&chat, &channel_id, |chat, _channel_id, cx| {
                    chat.toggle_camera(cx)
                }),
                on_toggle_screen_share: chat_action(&chat, &channel_id, |chat, _channel_id, cx| {
                    chat.toggle_screen_share(cx)
                }),
                on_watch: {
                    let watch_chat = chat.clone();
                    std::rc::Rc::new(move |user_id: String, cx: &mut gpui::App| {
                        let _ = watch_chat.update(cx, |chat, cx| {
                            chat.watch_screen_share(
                                &user_id,
                                crate::routes::authenticated::WatchSource::DmCall,
                                cx,
                            )
                        });
                    })
                },
                on_join: chat_action(&chat, &channel_id, |chat, channel_id, cx| {
                    chat.join_voice(None, channel_id.to_owned(), cx)
                }),
                on_hangup: chat_action(&chat, &channel_id, |chat, channel_id, cx| {
                    chat.call_view_hangup(channel_id, cx)
                }),
            },
        };
        (header, Some(view))
    }
}
