use super::*;

use gpui_tokio::Tokio;
use mutualzz_client::KnownSpaceMember;
use mutualzz_client::voice::{
    CallEffect, CallRecovery, CallRequest, CallTile, CallTileKind, HeldModifiers,
    VOICE_JOIN_TIMEOUT, VOICE_KEEP_ALIVE, VoiceCredentials, VoiceEffect, VoiceInputMode,
    VoiceSound, VoiceTarget, key_code_for_key, modifier_key_pressed,
};
use mutualzz_i18n::t;
use mutualzz_voice::libwebrtc::peer_connection_factory::PeerConnectionFactory;
use mutualzz_voice::mic_test::{MicTest, MicTestLevel, MicTestOptions};
use mutualzz_voice::noise::{NoiseFallback, NoiseQuality};
use mutualzz_voice::session::{
    SessionError, SessionEvent, UserAudioMix, VoiceSession, VoiceSessionOptions,
};
use mutualzz_voice::signaling::MediaKind;
use mutualzz_voice::video::VideoFeed;
use mutualzz_voice::{
    AudioDevices, DeviceOption, DeviceWatcher, PlatformAudio, device_options, resolve_device_id,
};

use crate::components::call::incoming_call_card::{
    IncomingCallCardData, SLIDE_DURATION, incoming_call_card,
};
use crate::components::call::player::floating_call_player::floating_call_player;
use crate::components::call::stage::{
    CallControlsData, CallJoin, CallScreen, CallStageData, CallTileData,
};
use crate::components::channel::channel_name::channel_name_plain;
use crate::components::user_settings::pages::app::app_voice_video_settings::{
    CameraTestView, MicTestView, PageGuard, VoiceVideoAction, VoiceVideoValues,
};
use crate::components::voice::member_row::VoiceChannelMember;
use crate::components::voice::screen_share_picker::{
    PickerAction, PickerSource, PickerTab, ScreenPickerState,
};
use crate::stores::account_settings_store;
use crate::stores::voice_store::VoiceStore;

const TEXT_INPUT_CONTEXT: &str = "TextInput";
const VOICE_APPLY_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(150);
const VIDEO_STATE_SYNC_DELAY: std::time::Duration = std::time::Duration::from_millis(250);
const DEVICE_CHANGE_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(300);

fn event_key_code(code: Option<&'static str>, keystroke: &gpui::Keystroke) -> Option<String> {
    code.map(str::to_owned)
        .or_else(|| key_code_for_key(&keystroke.key))
}

fn is_push_to_talk_key(code: Option<&str>, cx: &App) -> bool {
    code.is_some_and(|code| code == account_settings_store::local(cx).push_to_talk_key)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchSource {
    CallStage(String),
    ContextMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallFullscreen {
    Entering,
    Entered,
}

#[derive(Default)]
pub(crate) struct VoiceRuntime {
    factory: Option<PeerConnectionFactory>,
    session: Option<(u64, VoiceSession)>,
    connect_task: Option<Task<()>>,
    events_task: Option<Task<()>>,
    join_timeout: Option<Task<()>>,
    keep_alive: Option<Task<()>>,
    voice_apply: Option<Task<()>>,
    last_voice_status: Option<mutualzz_client::voice::VoiceConnectionStatus>,
    incoming_card: Option<IncomingCallCardData>,
    leaving_card: Option<(IncomingCallCardData, Task<()>)>,
    device_watcher: Option<DeviceWatcher>,
    device_changes: Option<Task<()>>,
    device_refresh: Option<Task<()>>,
    applied_output_device: Option<String>,
    camera_task: Option<Task<()>>,
    local_camera_preview: Option<VideoFeed>,
    joining_streams: HashSet<String>,
    call_fullscreen: Option<CallFullscreen>,
    video_state_sync: Option<Task<()>>,
    screen_picker: Option<ScreenPickerState>,
    screen_picker_task: Option<Task<()>>,
    screen_share_task: Option<Task<()>>,
    noise_suppression_pending: bool,
    deep_filter_fallback_reason: Option<String>,
    mic_test: Option<MicTest>,
    mic_test_task: Option<Task<()>>,
    mic_test_level: Option<MicTestLevel>,
    mic_test_guard: std::sync::Weak<PageGuard>,
    mic_test_pending_guard: Option<std::sync::Arc<PageGuard>>,
    mic_test_generation: u64,
    camera_test: Option<mutualzz_voice::camera::CameraCapture>,
    camera_test_task: Option<Task<()>>,
    camera_test_active: bool,
    camera_test_guard: std::sync::Weak<PageGuard>,
    camera_test_pending_guard: Option<std::sync::Arc<PageGuard>>,
    camera_test_generation: u64,
}

impl Drop for VoiceRuntime {
    fn drop(&mut self) {
        if let Some((_generation, session)) = self.session.take() {
            session.shutdown();
        }
    }
}

struct VoiceConnectRequest {
    generation: u64,
    credentials: VoiceCredentials,
    self_mute: bool,
    self_deaf: bool,
    space_mute: bool,
    push_to_talk: bool,
}

impl ChatView {
    pub(crate) fn join_voice(
        &mut self,
        space_id: Option<String>,
        channel_id: String,
        cx: &mut Context<Self>,
    ) {
        self.state.update(cx, |state, cx| {
            state.voice_join(VoiceTarget {
                space_id,
                channel_id,
            });
            cx.notify();
        });
        self.drain_voice_effects(cx);
    }

    pub(crate) fn leave_voice(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.voice_leave();
            cx.notify();
        });
        self.drain_voice_effects(cx);
    }

    fn ringing_channels(&self, cx: &App) -> (Option<String>, Option<String>) {
        let do_not_disturb = self.own_status(cx) == "dnd";
        let state = self.state.read(cx);
        let Some(self_id) = state.current_user.as_ref().map(|user| user.id.as_str()) else {
            return (None, None);
        };
        (
            state
                .calls
                .incoming_ringing_channel_id(self_id, do_not_disturb)
                .map(str::to_owned),
            state
                .calls
                .outgoing_ringing_channel_id(self_id)
                .map(str::to_owned),
        )
    }

    pub(crate) fn sync_call_sounds(&mut self, cx: &mut Context<Self>) {
        let (incoming, outgoing) = self.ringing_channels(cx);
        let ringing_sound = if incoming.is_some() {
            Some(AppSound::CallIncoming)
        } else if outgoing.is_some() {
            Some(AppSound::CallOutgoing)
        } else {
            None
        };
        crate::stores::sound_store::set_loop(ringing_sound, cx);
        let status = self.state.read(cx).voice.status;
        let was_connected = self.voice_runtime.last_voice_status
            == Some(mutualzz_client::voice::VoiceConnectionStatus::Connected);
        if status == mutualzz_client::voice::VoiceConnectionStatus::Connected
            && !was_connected
            && ringing_sound.is_none()
        {
            crate::stores::sound_store::play(AppSound::CallConnect, cx);
        }
        self.voice_runtime.last_voice_status = Some(status);
    }

    pub(crate) fn incoming_call_elements(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let current = self.incoming_call_data(cx);
        let previous = std::mem::replace(&mut self.voice_runtime.incoming_card, current.clone());
        let is_current = |card: &IncomingCallCardData| {
            current
                .as_ref()
                .is_some_and(|current| current.channel_id == card.channel_id)
        };
        if let Some(previous) = previous.filter(|previous| !is_current(previous))
            && !mutualzz_ui::reduced_motion()
        {
            let clear = cx.spawn(async move |chat, cx| {
                cx.background_executor().timer(SLIDE_DURATION).await;
                let _ = chat.update(cx, |chat, cx| {
                    chat.voice_runtime.leaving_card = None;
                    cx.notify();
                });
            });
            self.voice_runtime.leaving_card = Some((previous, clear));
        }
        let leaving = self
            .voice_runtime
            .leaving_card
            .as_ref()
            .map(|(card, _clear)| card.clone())
            .filter(|card| !is_current(card));
        leaving
            .map(|card| (card, true))
            .into_iter()
            .chain(current.map(|card| (card, false)))
            .map(|(card, is_leaving)| incoming_call_card(card, is_leaving, window, cx))
            .collect()
    }

    fn incoming_call_data(&self, cx: &mut Context<Self>) -> Option<IncomingCallCardData> {
        let (incoming, _outgoing) = self.ringing_channels(cx);
        let channel_id = incoming.filter(|channel_id| {
            self.state.read(cx).call_stage.open_channel_id() != Some(channel_id.as_str())
        })?;
        let state = self.state.read(cx);
        let caller = state
            .calls
            .get(&channel_id)
            .and_then(|call| state.users.get(&call.initiator_id))
            .cloned();
        let group_name = state
            .channels
            .get(&channel_id)
            .filter(|channel| channel.channel_type == mutualzz_protocol::ChannelType::GroupDm)
            .and_then(|channel| channel.name.clone())
            .filter(|name| !name.is_empty());
        Some(IncomingCallCardData {
            channel_id,
            caller,
            group_name,
            rest: self.rest.clone(),
            chat: cx.weak_entity(),
        })
    }

    pub(crate) fn start_dm_call(&mut self, channel_id: &str, silent: bool, cx: &mut Context<Self>) {
        let now = chrono::Utc::now().timestamp_millis();
        self.update_voice_state(cx, |state| state.call_start(channel_id, silent, now));
    }

    pub(crate) fn accept_call(&mut self, channel_id: &str, cx: &mut Context<Self>) {
        self.update_voice_state(cx, |state| state.call_accept(channel_id));
    }

    pub(crate) fn decline_call(&mut self, channel_id: &str, cx: &mut Context<Self>) {
        self.update_voice_state(cx, |state| state.call_decline(channel_id));
    }

    pub(crate) fn set_user_voice_volume(
        &mut self,
        user_id: &str,
        volume: f32,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let mix = cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.mixes.set_volume(user_id, volume);
            if persist {
                store.save();
            }
            store.user_audio_mix(user_id)
        });
        self.apply_user_audio_mix(user_id, mix, cx);
    }

    pub(crate) fn toggle_user_voice_muted(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let mix = cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.mixes.toggle_muted(user_id);
            store.save();
            store.user_audio_mix(user_id)
        });
        self.apply_user_audio_mix(user_id, mix, cx);
    }

    pub(crate) fn set_screen_stream_volume(
        &mut self,
        user_id: &str,
        volume: f32,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let mix = cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.screen_mixes.set_volume(user_id, volume);
            if persist {
                store.save();
            }
            store.screen_audio_mix(user_id)
        });
        self.apply_screen_audio_mix(user_id, mix, cx);
    }

    pub(crate) fn toggle_screen_stream_muted(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let mix = cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.screen_mixes.toggle_muted(user_id);
            store.save();
            store.screen_audio_mix(user_id)
        });
        self.apply_screen_audio_mix(user_id, mix, cx);
    }

    fn apply_screen_audio_mix(&self, user_id: &str, mix: UserAudioMix, cx: &mut Context<Self>) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        session.set_screen_audio_mix(user_id, mix);
        let user_id = user_id.to_owned();
        Tokio::spawn(
            cx,
            async move { session.apply_user_audio_mix(&user_id).await },
        )
        .detach();
    }

    fn apply_user_audio_mix(&self, user_id: &str, mix: UserAudioMix, cx: &mut Context<Self>) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        session.set_user_audio_mix(user_id, mix);
        let user_id = user_id.to_owned();
        Tokio::spawn(
            cx,
            async move { session.apply_user_audio_mix(&user_id).await },
        )
        .detach();
    }

    pub(crate) fn drain_voice_effects(&mut self, cx: &mut Context<Self>) {
        let (effects, call_effects) = self.state.update(cx, |state, _cx| {
            (state.take_voice_effects(), state.take_call_effects())
        });
        self.apply_voice_effects(effects, cx);
        self.apply_call_effects(call_effects, cx);
    }

    fn send_call_request(&mut self, request: CallRequest, cx: &mut Context<Self>) {
        let CallRequest {
            opcode,
            fields,
            on_success,
            on_error,
        } = request;
        let sending = crate::stores::gateway_requests::request(opcode, fields, cx);
        cx.spawn(async move |chat, cx| {
            let recovery = match sending.await {
                Ok(_reply) => on_success,
                Err(_error) => on_error,
            };
            if recovery == CallRecovery::Nothing {
                return;
            }
            let _ = chat.update(cx, |chat, cx| {
                chat.update_voice_state(cx, |state| state.call_recover(recovery));
            });
        })
        .detach();
    }

    fn update_voice_state(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut mutualzz_client::ClientState),
    ) {
        self.state.update(cx, |state, cx| {
            update(state);
            cx.notify();
        });
        self.drain_voice_effects(cx);
    }

    fn current_voice_session(&self, generation: Option<u64>) -> Option<VoiceSession> {
        let (session_generation, session) = self.voice_runtime.session.as_ref()?;
        generation
            .is_none_or(|generation| generation == *session_generation)
            .then(|| session.clone())
    }

    pub(crate) fn apply_voice_effects(
        &mut self,
        effects: Vec<VoiceEffect>,
        cx: &mut Context<Self>,
    ) {
        for effect in effects {
            match effect {
                VoiceEffect::SendStateUpdate(payload) => {
                    let _ = self.gateway_commands.send(GatewayCommand::Request {
                        opcode: mutualzz_protocol::Opcode::VoiceStateUpdate,
                        nonce: mutualzz_client::generate_snowflake(),
                        fields: payload,
                    });
                }
                VoiceEffect::StartJoinTimeout => {
                    self.voice_runtime.join_timeout = Some(cx.spawn(async move |chat, cx| {
                        cx.background_executor().timer(VOICE_JOIN_TIMEOUT).await;
                        let _ = chat.update(cx, |chat, cx| {
                            chat.voice_runtime.join_timeout = None;
                            chat.update_voice_state(cx, |state| state.voice_join_timed_out());
                        });
                    }));
                }
                VoiceEffect::ClearJoinTimeout => self.voice_runtime.join_timeout = None,
                VoiceEffect::StartKeepAlive => {
                    self.voice_runtime.keep_alive = Some(cx.spawn(async move |chat, cx| {
                        loop {
                            cx.background_executor().timer(VOICE_KEEP_ALIVE).await;
                            if chat
                                .update(cx, |chat, cx| {
                                    chat.update_voice_state(cx, |state| state.voice_keep_alive())
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                    }));
                }
                VoiceEffect::StopKeepAlive => self.voice_runtime.keep_alive = None,
                VoiceEffect::Teardown => {
                    sound_store::stop_soundboard(cx);
                    self.voice_runtime.connect_task = None;
                    self.voice_runtime.events_task = None;
                    self.voice_runtime.camera_task = None;
                    self.voice_runtime.local_camera_preview = None;
                    if let Some((_generation, session)) = self.voice_runtime.session.take() {
                        Tokio::spawn(cx, async move { session.teardown().await }).detach();
                    }
                }
                VoiceEffect::Connect {
                    generation,
                    credentials,
                    self_mute,
                    self_deaf,
                    space_mute,
                    push_to_talk,
                } => self.connect_voice(
                    VoiceConnectRequest {
                        generation,
                        credentials,
                        self_mute,
                        self_deaf,
                        space_mute,
                        push_to_talk,
                    },
                    cx,
                ),
                VoiceEffect::StartMic { generation } => {
                    if let Some(session) = self.current_voice_session(Some(generation)) {
                        Tokio::spawn(cx, async move { session.start_mic().await }).detach();
                    }
                    if self.state.read(cx).voice.camera_enabled {
                        self.start_session_camera(cx);
                    }
                }
                VoiceEffect::ApplyMute {
                    self_mute,
                    self_deaf,
                    space_mute,
                    mic_test,
                } => {
                    if self_deaf {
                        sound_store::stop_soundboard(cx);
                    }
                    if let Some(session) = self.current_voice_session(None) {
                        Tokio::spawn(cx, async move {
                            session.set_space_mute(space_mute).await;
                            if mic_test {
                                session.set_output_silenced(true).await;
                            } else {
                                session.set_output_silenced(false).await;
                                session.set_self_deaf(self_deaf).await;
                            }
                            session.set_self_mute(self_mute).await;
                        })
                        .detach();
                    }
                }
                VoiceEffect::SetPushToTalkPressed(pressed) => {
                    if let Some(session) = self.current_voice_session(None) {
                        Tokio::spawn(cx, async move {
                            session.set_push_to_talk_pressed(pressed).await
                        })
                        .detach();
                    }
                }
                VoiceEffect::RestartMic => {
                    if let Some(session) = self.current_voice_session(None) {
                        Tokio::spawn(cx, async move { session.restart_mic().await }).detach();
                    }
                }
                VoiceEffect::PlaySound(sound) => sound_store::play(
                    match sound {
                        VoiceSound::MuteOn => AppSound::MuteOn,
                        VoiceSound::MuteOff => AppSound::MuteOff,
                        VoiceSound::DeafenOn => AppSound::DeafenOn,
                        VoiceSound::DeafenOff => AppSound::DeafenOff,
                        VoiceSound::CallDisconnect => AppSound::CallDisconnect,
                        VoiceSound::CallDecline => AppSound::CallDecline,
                        VoiceSound::UserJoin => AppSound::UserJoin,
                        VoiceSound::UserLeave => AppSound::UserLeave,
                        VoiceSound::PttStart => AppSound::PttStart,
                        VoiceSound::PttStop => AppSound::PttStop,
                    },
                    cx,
                ),
                VoiceEffect::PlaySoundboardSound(payload) => {
                    self.play_soundboard_effect(payload, cx);
                }
                VoiceEffect::SaveSettings(patch) => {
                    let rest = self.rest.clone();
                    Tokio::spawn(cx, async move {
                        if let Err(error) = rest.patch_settings(&patch).await {
                            eprintln!("failed to save voice preferences: {error:#}");
                        }
                    })
                    .detach();
                }
                VoiceEffect::ShowSpaceModerated(moderation) => {
                    self.space_moderated = Some(moderation);
                    cx.notify();
                }
                VoiceEffect::ShowError(message) => {
                    crate::components::toast::show_error(message, cx);
                }
            }
        }
    }

    pub(super) fn space_moderated_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let moderation = self.space_moderated?;
        let close_chat = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_chat.update(cx, |chat, cx| {
                chat.space_moderated = None;
                cx.notify();
            });
        });
        Some(
            crate::components::modals::space_moderated::space_moderated(moderation, on_close, cx)
                .into_any_element(),
        )
    }

    pub(super) fn user_bar_voice_controls(
        &self,
        state: &mutualzz_client::ClientState,
        account_id: &str,
        cx: &Context<Self>,
    ) -> crate::components::user::user_bar::UserBarVoiceControls {
        use crate::components::user::user_bar::{
            UserBarVoiceControls, VoicePill, VoicePillChannel,
        };
        use mutualzz_client::voice::VoiceConnectionStatus;

        let voice = &state.voice;
        let channel = voice
            .current_channel_id()
            .and_then(|channel_id| state.channels.get(channel_id));
        let failed = voice.status == VoiceConnectionStatus::Failed;
        let show_pill =
            channel.is_some() || voice.status == VoiceConnectionStatus::Connecting || failed;
        let pill = show_pill.then(|| {
            let subtitle = match channel {
                Some(channel) => match channel.space_id.as_deref() {
                    Some(space_id) => {
                        let space_name = state
                            .spaces
                            .iter()
                            .find(|space| space.id == space_id)
                            .map(|space| space.name.clone())
                            .unwrap_or_default();
                        Some(
                            format!(
                                "{} / {}",
                                channel_name_plain(channel.name.as_deref().unwrap_or_default()),
                                space_name
                            )
                            .trim()
                            .to_owned(),
                        )
                    }
                    None => Some(
                        channel
                            .name
                            .clone()
                            .filter(|name| !name.is_empty())
                            .or_else(|| {
                                channel
                                    .recipients
                                    .iter()
                                    .flatten()
                                    .find(|recipient| recipient.id != account_id)
                                    .map(|recipient| recipient.display_name().to_owned())
                            })
                            .unwrap_or_else(|| t("chat:call.inCall")),
                    ),
                },
                None if failed => Some(
                    voice
                        .error
                        .clone()
                        .unwrap_or_else(|| t("chat:voice.connection.unableToConnect")),
                ),
                None => None,
            };
            let space_channel = channel.and_then(|channel| {
                let space_id = channel.space_id.as_deref()?;
                let name = channel.name.clone().filter(|name| !name.is_empty())?;
                let space_name = state
                    .spaces
                    .iter()
                    .find(|space| space.id == space_id)
                    .map(|space| space.name.clone())
                    .unwrap_or_default();
                Some(VoicePillChannel { name, space_name })
            });
            let joined_at = state
                .voice_states
                .get(account_id)
                .filter(|voice_state| voice_state.channel_id.is_some())
                .and_then(|voice_state| voice_state.joined_at);
            let on_open_channel = channel.map(|channel| {
                let open_chat = cx.weak_entity();
                let channel_id = channel.id.clone();
                let open: crate::components::user::user_bar::UserBarAction =
                    Rc::new(move |window, cx| {
                        let _ = open_chat.update(cx, |chat, cx| {
                            chat.open_channel_by_id(&channel_id, window, cx);
                        });
                    });
                open
            });
            let hangup_chat = cx.weak_entity();
            VoicePill {
                status: voice.status,
                subtitle,
                space_channel,
                joined_at,
                can_hangup: voice.current_channel_id().is_some() || failed,
                on_open_channel,
                on_hangup: Rc::new(move |_window, cx| {
                    let _ = hangup_chat.update(cx, |chat, cx| chat.leave_voice(cx));
                }),
                camera_enabled: voice.camera_enabled,
                screen_share_enabled: voice.screen_share_enabled,
                screen_share_supports_audio: voice.screen_share_supports_audio,
                screen_share_audio_enabled: voice.screen_share_audio_enabled,
                on_toggle_camera: {
                    let camera_chat = cx.weak_entity();
                    let voice_channel_id = voice.current_channel_id().map(str::to_owned);
                    let enabling = !voice.camera_enabled;
                    Rc::new(move |window, cx| {
                        let _ = camera_chat.update(cx, |chat, cx| {
                            chat.toggle_camera(cx);
                            if let Some(channel_id) = voice_channel_id.as_deref()
                                && enabling
                                && chat.selected_channel_id.as_deref() != Some(channel_id)
                            {
                                chat.open_channel_by_id(channel_id, window, cx);
                            }
                        });
                    })
                },
                on_open_camera_menu: Self::camera_menu_opener(cx.weak_entity()),
                on_toggle_screen_share: {
                    let screen_chat = cx.weak_entity();
                    Rc::new(move |_window, cx| {
                        let _ = screen_chat.update(cx, |chat, cx| chat.toggle_screen_share(cx));
                    })
                },
                on_toggle_screen_audio: {
                    let audio_chat = cx.weak_entity();
                    Rc::new(move |_window, cx| {
                        let _ =
                            audio_chat.update(cx, |chat, cx| chat.toggle_screen_share_audio(cx));
                    })
                },
                noise_suppression: account_settings_store::local(cx).noise_suppression,
                noise_suppression_pending: self.noise_suppression_pending(),
                on_set_noise_suppression: {
                    let noise_chat = cx.weak_entity();
                    Rc::new(move |enabled, _window, cx| {
                        let _ = noise_chat
                            .update(cx, |chat, cx| chat.set_noise_suppression(enabled, cx));
                    })
                },
                soundboard: self.soundboard_picker_data(state, cx.weak_entity()),
            }
        });
        let mute_chat = cx.weak_entity();
        let deafen_chat = cx.weak_entity();
        UserBarVoiceControls {
            pill,
            effective_self_mute: voice.effective_self_mute(),
            space_mute: voice.space_mute,
            effective_self_deaf: voice.effective_self_deaf(),
            space_deaf: voice.space_deaf,
            on_toggle_mute: Rc::new(move |_window, cx| {
                let _ = mute_chat.update(cx, |chat, cx| chat.toggle_voice_mute(cx));
            }),
            on_toggle_deafen: Rc::new(move |_window, cx| {
                let _ = deafen_chat.update(cx, |chat, cx| chat.toggle_voice_deafen(cx));
            }),
        }
    }

    pub(crate) fn push_to_talk_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let code = event_key_code(event.code, &event.keystroke);
        if cx.global::<VoiceStore>().recording_push_to_talk_key {
            let Some(code) = code else {
                return false;
            };
            self.record_push_to_talk_key(code, cx);
            return true;
        }
        if event.is_held || !is_push_to_talk_key(code.as_deref(), cx) {
            return false;
        }
        self.push_to_talk_press(window, cx)
    }

    pub(crate) fn push_to_talk_key_up(&mut self, event: &gpui::KeyUpEvent, cx: &mut Context<Self>) {
        let code = event_key_code(event.code, &event.keystroke);
        if !is_push_to_talk_key(code.as_deref(), cx) {
            return;
        }
        self.update_voice_state(cx, |state| state.voice_push_to_talk_up());
    }

    pub(crate) fn push_to_talk_modifiers_changed(
        &mut self,
        event: &gpui::ModifiersChangedEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(code) = event.code else {
            return;
        };
        let held = HeldModifiers {
            shift: event.modifiers.shift,
            control: event.modifiers.control,
            alt: event.modifiers.alt,
            meta: event.modifiers.platform,
        };
        let Some(pressed) = event
            .key_pressed
            .or_else(|| modifier_key_pressed(code, held))
        else {
            return;
        };
        if cx.global::<VoiceStore>().recording_push_to_talk_key {
            if pressed {
                self.record_push_to_talk_key(code.to_owned(), cx);
            }
            return;
        }
        if !is_push_to_talk_key(Some(code), cx) {
            return;
        }
        if pressed {
            self.push_to_talk_press(window, cx);
        } else {
            self.update_voice_state(cx, |state| state.voice_push_to_talk_up());
        }
    }

    fn record_push_to_talk_key(&mut self, code: String, cx: &mut Context<Self>) {
        account_settings_store::update_local(cx, |settings| settings.push_to_talk_key = code);
        cx.global_mut::<VoiceStore>().recording_push_to_talk_key = false;
        cx.notify();
    }

    fn push_to_talk_press(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let state = self.state.read(cx);
        if state.effective_voice_input_mode() != VoiceInputMode::PushToTalk
            || state.voice.target.is_none()
        {
            return false;
        }
        let in_text_input = window
            .context_stack()
            .iter()
            .any(|context| context.contains(TEXT_INPUT_CONTEXT));
        if in_text_input {
            return false;
        }
        let mut handled = false;
        self.update_voice_state(cx, |state| handled = state.voice_push_to_talk_down());
        handled
    }

    pub(crate) fn sync_global_push_to_talk(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let watching = state.effective_voice_input_mode() == VoiceInputMode::PushToTalk
            && state.voice.target.is_some();
        let code = watching.then(|| account_settings_store::local(cx).push_to_talk_key.clone());
        let chat = cx.weak_entity();
        crate::main_process::global_push_to_talk::watch(
            code,
            Rc::new(move |pressed, cx| {
                let _ = chat.update(cx, |chat, cx| chat.global_push_to_talk(pressed, cx));
            }),
            cx,
        );
    }

    fn global_push_to_talk(&mut self, pressed: bool, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if state.effective_voice_input_mode() != VoiceInputMode::PushToTalk
            || (pressed && state.voice.target.is_none())
            || state.voice.push_to_talk_active == pressed
        {
            return;
        }
        if pressed {
            self.update_voice_state(cx, |state| {
                state.voice_push_to_talk_down();
            });
        } else {
            self.update_voice_state(cx, |state| state.voice_push_to_talk_up());
        }
    }

    pub(crate) fn push_to_talk_blur(&mut self, cx: &mut Context<Self>) {
        if self.state.read(cx).voice.push_to_talk_active {
            self.update_voice_state(cx, |state| state.voice_push_to_talk_blur());
        }
    }

    pub(crate) fn update_voice_settings(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut account_settings_store::LocalAccountSettings),
    ) {
        account_settings_store::update_local(cx, update);
        let settings = account_settings_store::local(cx).clone();
        self.state.update(cx, |state, cx| {
            state.voice.input_mode = settings.voice_input_mode;
            state.voice.speaking_threshold = Some(settings.speaking_threshold());
            cx.notify();
        });
        self.voice_runtime.voice_apply = Some(cx.spawn(async move |chat, cx| {
            cx.background_executor().timer(VOICE_APPLY_DEBOUNCE).await;
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.voice_apply = None;
                chat.apply_voice_settings(cx);
            });
        }));
    }

    pub(super) fn voice_video_values(&mut self, cx: &App) -> VoiceVideoValues {
        let mic_test = self.mic_test_view();
        let camera_test = self.camera_test_view();
        let state = self.state.read(cx);
        let store = cx.global::<VoiceStore>();
        VoiceVideoValues {
            mic_test,
            camera_test,
            noise_suppression_pending: self.voice_runtime.noise_suppression_pending,
            deep_filter_fallback_reason: self.voice_runtime.deep_filter_fallback_reason.clone(),
            cameras: store.cameras.clone(),
            current_camera_device_id: store.current_camera_device_id.clone(),
            inputs: store.inputs.clone(),
            outputs: store.outputs.clone(),
            current_input_device_id: store.current_input_device_id.clone(),
            current_output_device_id: store.current_output_device_id.clone(),
            settings: account_settings_store::local(cx).clone(),
            has_active_voice_target: state.voice.target.is_some(),
            can_use_vad: state.can_use_vad_in_current_channel(),
            effective_input_mode: state.effective_voice_input_mode(),
            recording_push_to_talk_key: cx.global::<VoiceStore>().recording_push_to_talk_key,
            soundboard_volume: cx.global::<VoiceStore>().soundboard.soundboard_volume,
        }
    }

    pub(super) fn handle_voice_video_action(
        &mut self,
        action: VoiceVideoAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            VoiceVideoAction::SetMicrophoneVolume(value) => {
                self.update_voice_settings(cx, |settings| {
                    settings.microphone_volume = account_settings_store::clamp_voice_volume(value)
                })
            }
            VoiceVideoAction::SetSpeakerVolume(value) => {
                self.update_voice_settings(cx, |settings| {
                    settings.speaker_volume = account_settings_store::clamp_voice_volume(value)
                })
            }
            VoiceVideoAction::SetSoundboardVolume(value) => {
                self.set_soundboard_volume(value, true, cx)
            }
            VoiceVideoAction::SetInputMode(mode) => {
                self.update_voice_settings(cx, |settings| settings.voice_input_mode = mode)
            }
            VoiceVideoAction::SetSensitivityAuto(auto) => self
                .update_voice_settings(cx, |settings| settings.voice_input_sensitivity_auto = auto),
            VoiceVideoAction::SetSensitivity(value) => self
                .update_voice_settings(cx, |settings| settings.set_voice_input_sensitivity(value)),
            VoiceVideoAction::SetInputDevice(device_id) => {
                self.set_voice_input_device(device_id, cx)
            }
            VoiceVideoAction::SetOutputDevice(device_id) => {
                self.set_voice_output_device(device_id, cx)
            }
            VoiceVideoAction::StartMicTest => self.start_mic_test(cx),
            VoiceVideoAction::SetNoiseSuppression(enabled) => {
                self.set_noise_suppression(enabled, cx)
            }
            VoiceVideoAction::SetNoiseSuppressionQuality(quality) => {
                self.set_noise_suppression_quality(quality, cx)
            }
            VoiceVideoAction::StartCameraTest => self.start_camera_test(cx),
            VoiceVideoAction::StopCameraTest => self.stop_camera_test(cx),
            VoiceVideoAction::SetCameraDevice(device_id) => {
                let testing = self.voice_runtime.camera_test_active;
                self.set_camera_device(device_id, cx);
                if testing {
                    self.start_camera_test(cx);
                }
            }
            VoiceVideoAction::StopMicTest => self.stop_mic_test(cx),
            VoiceVideoAction::RecordPushToTalkKey => {
                cx.global_mut::<VoiceStore>().recording_push_to_talk_key = true;
                cx.notify();
            }
        }
    }

    fn apply_voice_settings(&self, cx: &mut Context<Self>) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        let settings = account_settings_store::local(cx).clone();
        let push_to_talk =
            self.state.read(cx).effective_voice_input_mode() == VoiceInputMode::PushToTalk;
        session.set_microphone_volume(settings.microphone_volume);
        Tokio::spawn(cx, async move {
            session.set_input_mode(push_to_talk).await;
            session.set_speaker_volume(settings.speaker_volume).await;
        })
        .detach();
    }

    pub(crate) fn toggle_voice_mute(&mut self, cx: &mut Context<Self>) {
        self.update_voice_state(cx, |state| state.voice_toggle_mute());
    }

    pub(crate) fn toggle_voice_deafen(&mut self, cx: &mut Context<Self>) {
        self.update_voice_state(cx, |state| state.voice_toggle_deafen());
    }

    fn voice_factory(&mut self) -> PeerConnectionFactory {
        self.voice_runtime
            .factory
            .get_or_insert_with(PeerConnectionFactory::default)
            .clone()
    }

    pub(super) fn resolved_devices(cx: &App) -> (Option<String>, Option<String>) {
        let store = cx.global::<VoiceStore>();
        (
            resolve_device_id(store.current_input_device_id.as_deref(), true),
            resolve_device_id(store.current_output_device_id.as_deref(), false),
        )
    }

    pub(crate) fn start_device_watch(&mut self, cx: &mut Context<Self>) {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<()>();
        self.voice_runtime.device_watcher = DeviceWatcher::new(move || {
            let _ = sender.send(());
        });
        self.voice_runtime.device_changes = Some(cx.spawn(async move |chat, cx| {
            while receiver.recv().await.is_some() {
                loop {
                    cx.background_executor().timer(DEVICE_CHANGE_DEBOUNCE).await;
                    let mut more = false;
                    while receiver.try_recv().is_ok() {
                        more = true;
                    }
                    if !more {
                        break;
                    }
                }
                if chat
                    .update(cx, |chat, cx| chat.refresh_audio_devices(true, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
        self.refresh_audio_devices(false, cx);
    }

    fn refresh_audio_devices(&mut self, from_device_change: bool, cx: &mut Context<Self>) {
        let factory = self.voice_factory();
        let enumerate = Tokio::spawn(cx, async move {
            let devices = PlatformAudio::acquire(&factory)
                .map(|audio| audio.devices())
                .unwrap_or_default();
            let cameras = tokio::task::spawn_blocking(mutualzz_voice::camera::list_cameras)
                .await
                .unwrap_or_default();
            (devices, cameras)
        });
        self.voice_runtime.device_refresh = Some(cx.spawn(async move |chat, cx| {
            let (devices, cameras) = enumerate.await.unwrap_or_default();
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.device_refresh = None;
                let camera_enabled = chat.state.read(cx).voice.camera_enabled;
                let cameras = cameras
                    .into_iter()
                    .map(|camera| DeviceOption {
                        id: camera.id,
                        label: camera.name,
                    })
                    .collect();
                cx.update_global::<VoiceStore, _>(|store, _cx| {
                    store.apply_cameras(cameras, camera_enabled)
                });
                chat.apply_audio_devices(devices, from_device_change, cx);
            });
        }));
    }

    fn apply_audio_devices(
        &mut self,
        devices: AudioDevices,
        from_device_change: bool,
        cx: &mut Context<Self>,
    ) {
        let inputs = device_options(&devices.inputs, true);
        let outputs = device_options(&devices.outputs, false);
        let (input_changed, follows_default) = cx.update_global::<VoiceStore, _>(|store, _cx| {
            let input_changed = store.apply_devices(inputs, outputs);
            (input_changed, store.follows_system_default_input())
        });
        if input_changed {
            self.stop_mic_test(cx);
        }
        let restart_mic = from_device_change && (input_changed || follows_default);
        self.apply_session_devices(restart_mic, cx);
        cx.notify();
    }

    fn start_session_camera(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        let device_id = cx.global::<VoiceStore>().current_camera_device_id.clone();
        let starting = Tokio::spawn(cx, async move {
            let started = session.start_camera(device_id).await;
            let preview = session.local_camera_preview().await;
            (started, preview)
        });
        self.voice_runtime.camera_task = Some(cx.spawn(async move |chat, cx| {
            let (started, preview) = starting
                .await
                .unwrap_or((Err(SessionError::Camera(String::new())), None));
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.camera_task = None;
                match started {
                    Ok(()) => {
                        chat.set_camera_live(preview.is_some(), cx);
                        chat.voice_runtime.local_camera_preview = preview;
                    }
                    Err(error) => {
                        eprintln!("camera failed: {error}");
                        show_camera_error(&error, cx);
                        chat.voice_runtime.local_camera_preview = None;
                        chat.set_camera_live(false, cx);
                        chat.state
                            .update(cx, |state, _cx| state.voice.camera_enabled = false);
                    }
                }
                cx.notify();
            });
        }));
    }

    fn stop_session_camera(&mut self, cx: &mut Context<Self>) {
        self.voice_runtime.camera_task = None;
        self.voice_runtime.local_camera_preview = None;
        self.set_camera_live(false, cx);
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        Tokio::spawn(cx, async move { session.stop_camera().await }).detach();
    }

    pub(crate) fn toggle_camera(&mut self, cx: &mut Context<Self>) {
        let enabled = self.state.update(cx, |state, cx| {
            state.voice.camera_enabled = !state.voice.camera_enabled;
            cx.notify();
            state.voice.camera_enabled
        });
        if !enabled {
            self.stop_session_camera(cx);
            return;
        }
        cx.update_global::<VoiceStore, _>(|store, _cx| store.ensure_camera_selected());
        if self.state.read(cx).voice.status
            == mutualzz_client::voice::VoiceConnectionStatus::Connected
        {
            self.start_session_camera(cx);
        }
    }

    pub(crate) fn set_camera_device(&mut self, device_id: String, cx: &mut Context<Self>) {
        let changed = cx.update_global::<VoiceStore, _>(|store, _cx| {
            let changed = store.current_camera_device_id.as_deref() != Some(device_id.as_str());
            store.current_camera_device_id = Some(device_id);
            store.save();
            changed
        });
        let state = self.state.read(cx);
        if changed
            && state.voice.camera_enabled
            && state.voice.status == mutualzz_client::voice::VoiceConnectionStatus::Connected
        {
            self.start_session_camera(cx);
        }
        cx.notify();
    }

    pub(crate) fn camera_menu_opener(
        menu_chat: gpui::WeakEntity<Self>,
    ) -> crate::components::call::camera_menu_button::CameraMenuOpener {
        Rc::new(move |position, window, cx| {
            let _ = menu_chat.update(cx, |chat, cx| chat.open_camera_menu(position, window, cx));
        })
    }

    fn open_camera_menu(
        &mut self,
        position: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = cx.global::<VoiceStore>();
        let selected = store
            .current_camera_device_id
            .clone()
            .or_else(|| {
                store
                    .cameras
                    .iter()
                    .find(|camera| camera.id == mutualzz_voice::DEFAULT_DEVICE_ID)
                    .map(|camera| camera.id.clone())
            })
            .or_else(|| store.cameras.first().map(|camera| camera.id.clone()));
        let unknown = t("settings:voice.unknownCamera");
        let entries = store
            .cameras
            .iter()
            .map(|camera| {
                let device_id = camera.id.clone();
                let select_chat = cx.weak_entity();
                let label = if camera.label.is_empty() {
                    unknown.clone()
                } else {
                    camera.label.clone()
                };
                crate::components::context_menu::ContextMenuEntry::Item(
                    crate::components::context_item::ContextItem::new(label, move |_window, cx| {
                        let device_id = device_id.clone();
                        let _ = select_chat
                            .update(cx, |chat, cx| chat.set_camera_device(device_id, cx));
                    })
                    .end_check(selected.as_deref() == Some(camera.id.as_str())),
                )
            })
            .collect();
        let elevation = crate::components::paper::embossed(5, 1);
        self.camera_menu.update(cx, |menu, cx| {
            menu.show_above(position, elevation, entries, window, cx)
        });
    }

    pub(crate) fn set_noise_suppression(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if account_settings_store::local(cx).noise_suppression == enabled {
            return;
        }
        account_settings_store::update_local(cx, |settings| settings.noise_suppression = enabled);
        self.stop_mic_test(cx);
        cx.notify();
        if self.state.read(cx).voice.status
            != mutualzz_client::voice::VoiceConnectionStatus::Connected
            || self.voice_runtime.noise_suppression_pending
        {
            return;
        }
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        self.voice_runtime.noise_suppression_pending = true;
        let applying = Tokio::spawn(
            cx,
            async move { session.set_noise_suppression(enabled).await },
        );
        cx.spawn(async move |chat, cx| {
            let _ = applying.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.noise_suppression_pending = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn wanted_noise_suppression_quality(&self, cx: &App) -> NoiseQuality {
        if self.voice_runtime.deep_filter_fallback_reason.is_none() {
            account_settings_store::local(cx).noise_suppression_quality
        } else {
            NoiseQuality::Standard
        }
    }

    fn handle_deep_filter_fallback(
        &mut self,
        reason: String,
        from_session: bool,
        cx: &mut Context<Self>,
    ) {
        if self.voice_runtime.deep_filter_fallback_reason.is_some() {
            return;
        }
        self.voice_runtime.deep_filter_fallback_reason = Some(reason);
        cx.notify();
        if !from_session {
            return;
        }
        if let Some(session) = self.current_voice_session(None) {
            Tokio::spawn(cx, async move {
                let _ = session
                    .set_noise_suppression_quality(NoiseQuality::Standard)
                    .await;
            })
            .detach();
        }
    }

    fn noise_fallback_listener(&self, cx: &mut Context<Self>) -> NoiseFallback {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<String>();
        cx.spawn(async move |chat, cx| {
            while let Some(reason) = receiver.recv().await {
                if chat
                    .update(cx, |chat, cx| {
                        chat.handle_deep_filter_fallback(reason, false, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        std::sync::Arc::new(move |reason| {
            let _ = sender.send(reason);
        })
    }

    pub(crate) fn set_noise_suppression_quality(
        &mut self,
        quality: NoiseQuality,
        cx: &mut Context<Self>,
    ) {
        account_settings_store::update_local(cx, |settings| {
            settings.noise_suppression_quality = quality
        });
        self.voice_runtime.deep_filter_fallback_reason = None;
        self.stop_mic_test(cx);
        cx.notify();
        if self.state.read(cx).voice.status
            != mutualzz_client::voice::VoiceConnectionStatus::Connected
            || self.voice_runtime.noise_suppression_pending
        {
            return;
        }
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        self.voice_runtime.noise_suppression_pending = true;
        let applying = Tokio::spawn(cx, async move {
            session.set_noise_suppression_quality(quality).await
        });
        cx.spawn(async move |chat, cx| {
            let _ = applying.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.noise_suppression_pending = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn noise_suppression_pending(&self) -> bool {
        self.voice_runtime.noise_suppression_pending
    }

    pub(crate) fn toggle_screen_share(&mut self, cx: &mut Context<Self>) {
        if self.state.read(cx).voice.screen_share_enabled {
            self.stop_active_screen_share(cx);
            return;
        }
        self.open_screen_share_picker(cx);
    }

    fn open_screen_share_picker(&mut self, cx: &mut Context<Self>) {
        if self.state.read(cx).voice.status
            != mutualzz_client::voice::VoiceConnectionStatus::Connected
        {
            return;
        }
        let listing = Tokio::spawn(cx, async move {
            tokio::task::spawn_blocking(mutualzz_voice::screen::list_sources)
                .await
                .unwrap_or_default()
        });
        self.voice_runtime.screen_picker_task = Some(cx.spawn(async move |chat, cx| {
            let sources = listing.await.unwrap_or_default();
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.screen_picker_task = None;
                let store = cx.global::<AppStore>();
                let sources: Vec<PickerSource> = sources
                    .into_iter()
                    .map(|source| PickerSource {
                        is_screen: mutualzz_voice::screen::is_screen_source(&source.id),
                        thumbnail: source
                            .thumbnail
                            .and_then(crate::components::voice::video_view::bgra_image),
                        id: source.id,
                        name: source.name,
                    })
                    .collect();
                let selected = sources
                    .iter()
                    .find(|source| source.is_screen)
                    .or_else(|| sources.first())
                    .map(|source| source.id.clone());
                chat.voice_runtime.screen_picker = Some(ScreenPickerState {
                    sources,
                    selected,
                    include_audio: store.screen_share_include_audio,
                    quality: store.screen_share_quality.clone(),
                    tab: PickerTab::Screen,
                });
                cx.notify();
            });
        }));
    }

    pub(crate) fn handle_screen_picker_action(
        &mut self,
        action: PickerAction,
        cx: &mut Context<Self>,
    ) {
        let Some(picker) = self.voice_runtime.screen_picker.as_mut() else {
            return;
        };
        match action {
            PickerAction::SetTab(tab) => picker.tab = tab,
            PickerAction::Select(source_id) => picker.selected = Some(source_id),
            PickerAction::SetQuality(quality) => picker.quality = quality,
            PickerAction::SetIncludeAudio(include_audio) => picker.include_audio = include_audio,
            PickerAction::Cancel => self.voice_runtime.screen_picker = None,
            PickerAction::GoLive => {
                let Some(source_id) = picker.selected.clone() else {
                    return;
                };
                let include_audio = picker.include_audio;
                let quality = picker.quality.clone();
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.screen_share_include_audio = include_audio;
                    store.screen_share_quality = quality.clone();
                    store.save();
                });
                self.voice_runtime.screen_picker = None;
                self.start_screen_share(source_id, quality, include_audio, cx);
            }
        }
        cx.notify();
    }

    fn start_screen_share(
        &mut self,
        source_id: String,
        quality: String,
        include_audio: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        self.state.update(cx, |state, cx| {
            state.voice.screen_share_enabled = true;
            state.voice.screen_share_starting = true;
            state.voice.screen_share_audio_enabled = include_audio;
            state.voice.screen_share_supports_audio = include_audio;
            cx.notify();
        });
        let starting = Tokio::spawn(cx, async move {
            let started = session
                .start_screen_share(source_id, quality, include_audio)
                .await;
            if matches!(started, Ok(false)) {
                session.set_screen_share_audio_muted(true).await;
            }
            if started.is_err() {
                session.stop_screen_share().await;
            }
            started
        });
        self.voice_runtime.screen_share_task = Some(cx.spawn(async move |chat, cx| {
            let started = starting.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.screen_share_task = None;
                match started {
                    Ok(Ok(has_audio)) => {
                        chat.state.update(cx, |state, cx| {
                            state.voice.screen_share_audio_enabled = has_audio;
                            state.voice.screen_share_supports_audio = has_audio;
                            state.voice.screen_share_starting = false;
                            cx.notify();
                        });
                        crate::stores::sound_store::play(AppSound::StreamStart, cx);
                    }
                    Ok(Err(error)) => {
                        eprintln!("screen share failed: {error}");
                        show_video_limit_error(&error, cx);
                        chat.state.update(cx, |state, cx| {
                            state.voice.clear_screen_share();
                            cx.notify();
                        });
                    }
                    Err(_) => chat.state.update(cx, |state, cx| {
                        state.voice.clear_screen_share();
                        cx.notify();
                    }),
                }
            });
        }));
    }

    fn stop_active_screen_share(&mut self, cx: &mut Context<Self>) {
        let was_sharing = self.state.update(cx, |state, cx| {
            let was_sharing = state.voice.screen_share_enabled;
            state.voice.clear_screen_share();
            cx.notify();
            was_sharing
        });
        self.voice_runtime.screen_share_task = None;
        if let Some(session) = self.current_voice_session(None) {
            Tokio::spawn(cx, async move { session.stop_screen_share().await }).detach();
        }
        if was_sharing {
            crate::stores::sound_store::play(AppSound::StreamStop, cx);
        }
    }

    pub(crate) fn toggle_screen_share_audio(&mut self, cx: &mut Context<Self>) {
        let muted = self.state.update(cx, |state, cx| {
            if !state.voice.screen_share_enabled {
                return None;
            }
            state.voice.screen_share_audio_enabled = !state.voice.screen_share_audio_enabled;
            cx.notify();
            Some(!state.voice.screen_share_audio_enabled)
        });
        let (Some(muted), Some(session)) = (muted, self.current_voice_session(None)) else {
            return;
        };
        Tokio::spawn(cx, async move {
            session.set_screen_share_audio_muted(muted).await
        })
        .detach();
    }

    pub(crate) fn screen_share_picker_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picker = self.voice_runtime.screen_picker.as_ref()?;
        let chat = cx.weak_entity();
        Some(
            crate::components::voice::screen_share_picker::screen_share_picker(
                picker,
                Rc::new(move |action, cx| {
                    let _ =
                        chat.update(cx, |chat, cx| chat.handle_screen_picker_action(action, cx));
                }),
                window,
                cx,
            )
            .into_any_element(),
        )
    }

    fn apply_session_devices(&mut self, restart_mic: bool, cx: &mut Context<Self>) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        let (input_device, output_device) = Self::resolved_devices(cx);
        let output_changed =
            output_device.is_some() && output_device != self.voice_runtime.applied_output_device;
        if output_changed {
            self.voice_runtime.applied_output_device = output_device.clone();
        }
        let restart_mic = restart_mic
            && self.state.read(cx).voice.status
                == mutualzz_client::voice::VoiceConnectionStatus::Connected;
        Tokio::spawn(cx, async move {
            session.set_input_device_id(input_device).await;
            if output_changed {
                session.set_output_device_id(output_device).await;
            }
            if restart_mic {
                let _ = session.restart_mic().await;
            }
        })
        .detach();
    }

    pub(super) fn start_mic_test(&mut self, cx: &mut Context<Self>) {
        self.stop_mic_test(cx);
        self.voice_runtime.mic_test_generation += 1;
        let generation = self.voice_runtime.mic_test_generation;
        let level = MicTestLevel::default();
        let (guard_sender, guard_receiver) = tokio::sync::oneshot::channel::<()>();
        let guard = std::sync::Arc::new(PageGuard::new(guard_sender));
        self.voice_runtime.mic_test_guard = std::sync::Arc::downgrade(&guard);
        self.voice_runtime.mic_test_pending_guard = Some(guard);
        self.voice_runtime.mic_test_level = Some(level.clone());
        self.update_voice_state(cx, |state| state.voice_begin_mic_test_isolation());

        let factory = self.voice_factory();
        let session = self.current_voice_session(None);
        let (input_device_id, output_device_id) = Self::resolved_devices(cx);
        let noise_suppression = account_settings_store::local(cx).noise_suppression;
        let noise_suppression_quality = self.wanted_noise_suppression_quality(cx);
        let on_noise_fallback = Some(self.noise_fallback_listener(cx));
        let starting = Tokio::spawn(cx, async move {
            let (keep_recording, keep_playout) = match session.as_ref() {
                Some(session) => (session.has_mic().await, !session.is_self_deaf().await),
                None => (false, false),
            };
            MicTest::start(
                factory,
                MicTestOptions {
                    input_device_id,
                    output_device_id,
                    keep_recording,
                    keep_playout,
                    level,
                    noise_suppression,
                    noise_suppression_quality,
                    on_noise_fallback,
                },
            )
            .await
        });
        self.voice_runtime.mic_test_task = Some(cx.spawn(async move |chat, cx| {
            let started = starting.await.ok().and_then(Result::ok);
            let still_wanted = chat
                .update(cx, |chat, cx| {
                    if chat.voice_runtime.mic_test_generation != generation {
                        return false;
                    }
                    match started {
                        Some(test) => {
                            chat.voice_runtime.mic_test = Some(test);
                            true
                        }
                        None => {
                            chat.stop_mic_test(cx);
                            false
                        }
                    }
                })
                .unwrap_or(false);
            if !still_wanted {
                return;
            }
            let _ = guard_receiver.await;
            let _ = chat.update(cx, |chat, cx| {
                if chat.voice_runtime.mic_test_generation == generation {
                    chat.stop_mic_test(cx);
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn start_camera_test(&mut self, cx: &mut Context<Self>) {
        self.stop_camera_test(cx);
        cx.update_global::<VoiceStore, _>(|store, _cx| store.ensure_camera_selected());
        self.voice_runtime.camera_test_generation += 1;
        let generation = self.voice_runtime.camera_test_generation;
        let (guard_sender, guard_receiver) = tokio::sync::oneshot::channel::<()>();
        let guard = std::sync::Arc::new(PageGuard::new(guard_sender));
        self.voice_runtime.camera_test_guard = std::sync::Arc::downgrade(&guard);
        self.voice_runtime.camera_test_pending_guard = Some(guard);
        self.voice_runtime.camera_test_active = true;
        let device_id = cx.global::<VoiceStore>().current_camera_device_id.clone();
        let starting = Tokio::spawn(cx, async move {
            tokio::task::spawn_blocking(move || {
                mutualzz_voice::camera::CameraCapture::start(
                    device_id,
                    mutualzz_voice::camera::TEST_RESOLUTION,
                )
            })
            .await
        });
        self.voice_runtime.camera_test_task = Some(cx.spawn(async move |chat, cx| {
            let capture = starting
                .await
                .ok()
                .and_then(Result::ok)
                .and_then(Result::ok);
            let still_wanted = chat
                .update(cx, |chat, cx| {
                    if chat.voice_runtime.camera_test_generation != generation {
                        if let Some(capture) = capture {
                            drop_capture(capture, cx);
                        }
                        return false;
                    }
                    match capture {
                        Some(capture) => {
                            chat.voice_runtime.camera_test = Some(capture);
                            cx.notify();
                            true
                        }
                        None => {
                            chat.stop_camera_test(cx);
                            false
                        }
                    }
                })
                .unwrap_or(false);
            if !still_wanted {
                return;
            }
            let _ = guard_receiver.await;
            let _ = chat.update(cx, |chat, cx| {
                if chat.voice_runtime.camera_test_generation == generation {
                    chat.stop_camera_test(cx);
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn stop_camera_test(&mut self, cx: &mut Context<Self>) {
        let was_active = std::mem::take(&mut self.voice_runtime.camera_test_active);
        self.voice_runtime.camera_test_generation += 1;
        self.voice_runtime.camera_test_task = None;
        self.voice_runtime.camera_test_pending_guard = None;
        self.voice_runtime.camera_test_guard = std::sync::Weak::new();
        if let Some(capture) = self.voice_runtime.camera_test.take() {
            drop_capture(capture, cx);
        }
        if was_active {
            cx.notify();
        }
    }

    fn camera_test_view(&mut self) -> Option<CameraTestView> {
        if !self.voice_runtime.camera_test_active {
            return None;
        }
        let guard = self
            .voice_runtime
            .camera_test_pending_guard
            .take()
            .or_else(|| self.voice_runtime.camera_test_guard.upgrade());
        Some(CameraTestView {
            feed: self
                .voice_runtime
                .camera_test
                .as_ref()
                .map(|capture| capture.preview()),
            guard,
        })
    }

    pub(super) fn stop_mic_test(&mut self, cx: &mut Context<Self>) {
        let was_testing = self.voice_runtime.mic_test_level.take().is_some();
        self.voice_runtime.mic_test_generation += 1;
        self.voice_runtime.mic_test_task = None;
        self.voice_runtime.mic_test_pending_guard = None;
        self.voice_runtime.mic_test_guard = std::sync::Weak::new();
        if let Some(test) = self.voice_runtime.mic_test.take() {
            test.stop();
        }
        if was_testing {
            self.update_voice_state(cx, |state| state.voice_end_mic_test_isolation());
            cx.notify();
        }
    }

    fn mic_test_view(&mut self) -> Option<MicTestView> {
        let level = self.voice_runtime.mic_test_level.clone()?;
        let guard = self
            .voice_runtime
            .mic_test_pending_guard
            .take()
            .or_else(|| self.voice_runtime.mic_test_guard.upgrade());
        Some(MicTestView { level, guard })
    }

    pub(super) fn set_voice_input_device(&mut self, device_id: String, cx: &mut Context<Self>) {
        let changed = cx.update_global::<VoiceStore, _>(|store, _cx| {
            let changed = store.current_input_device_id.as_deref() != Some(device_id.as_str());
            store.current_input_device_id = Some(device_id);
            store.save();
            changed
        });
        if changed {
            self.stop_mic_test(cx);
        }
        self.apply_session_devices(changed, cx);
        cx.notify();
    }

    pub(super) fn set_voice_output_device(&mut self, device_id: String, cx: &mut Context<Self>) {
        cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.current_output_device_id = Some(device_id);
            store.save();
        });
        self.apply_session_devices(false, cx);
        cx.notify();
    }

    fn connect_voice(&mut self, request: VoiceConnectRequest, cx: &mut Context<Self>) {
        let factory = self.voice_factory();
        let (input_device_id, output_device_id) = Self::resolved_devices(cx);
        self.voice_runtime.applied_output_device = output_device_id.clone();
        let self_user_id = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
            .unwrap_or_default();
        let generation = request.generation;
        let options = VoiceSessionOptions {
            endpoint: request.credentials.endpoint,
            token: request.credentials.token,
            self_user_id,
            input_device_id,
            output_device_id,
            self_mute: request.self_mute,
            self_deaf: request.self_deaf,
            space_mute: request.space_mute,
            push_to_talk: request.push_to_talk,
            microphone_volume: account_settings_store::local(cx).microphone_volume,
            noise_suppression: account_settings_store::local(cx).noise_suppression,
            noise_suppression_quality: self.wanted_noise_suppression_quality(cx),
            speaker_volume: account_settings_store::local(cx).speaker_volume,
            user_audio_mixes: cx.global::<VoiceStore>().user_audio_mixes(),
            screen_audio_mixes: cx.global::<VoiceStore>().screen_audio_mixes(),
        };
        let (event_sender, event_receiver) = tokio::sync::mpsc::unbounded_channel();
        let connecting = Tokio::spawn(cx, VoiceSession::connect(factory, options, event_sender));
        self.voice_runtime.connect_task = Some(cx.spawn(async move |chat, cx| {
            let result = match connecting.await {
                Ok(result) => result.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.connect_task = None;
                match result {
                    Ok(session) => {
                        let connected = chat
                            .state
                            .update(cx, |state, _cx| state.voice_connected(generation));
                        if connected {
                            chat.voice_runtime.session = Some((generation, session));
                            chat.listen_voice_events(event_receiver, cx);
                        } else {
                            Tokio::spawn(cx, async move { session.teardown().await }).detach();
                        }
                        cx.notify();
                        chat.drain_voice_effects(cx);
                    }
                    Err(message) => {
                        eprintln!("voice connection failed: {message}");
                        chat.update_voice_state(cx, |state| {
                            state.voice_connect_failed(generation, message)
                        });
                    }
                }
            });
        }));
    }

    fn listen_voice_events(
        &mut self,
        mut events: tokio::sync::mpsc::UnboundedReceiver<SessionEvent>,
        cx: &mut Context<Self>,
    ) {
        self.voice_runtime.events_task = Some(cx.spawn(async move |chat, cx| {
            while let Some(event) = events.recv().await {
                let handled = chat.update(cx, |chat, cx| match event {
                    SessionEvent::SocketClosed { code, reason } => {
                        chat.update_voice_state(cx, |state| {
                            state.voice_socket_closed(code, reason)
                        });
                    }
                    SessionEvent::MicFailed => {
                        chat.update_voice_state(cx, |state| state.voice_mic_failed());
                    }
                    SessionEvent::NoiseSuppressionFallback { reason } => {
                        chat.handle_deep_filter_fallback(reason, true, cx);
                    }
                    SessionEvent::Levels(levels) => {
                        let levels: Vec<(String, f32)> = levels
                            .into_iter()
                            .map(|level| (level.user_id, level.level))
                            .collect();
                        let now = crate::components::channel::channel_list::now_millis();
                        chat.state.update(cx, |state, cx| {
                            if state.voice_apply_levels(&levels, now) {
                                cx.notify();
                            }
                        });
                    }
                    SessionEvent::AudioConsumed {
                        user_id,
                        producer_id,
                        kind: MediaKind::ScreenAudio,
                    } => {
                        chat.state.update(cx, |state, cx| {
                            state
                                .voice
                                .video
                                .on_screen_audio_consumed(&user_id, &producer_id);
                            cx.notify();
                        });
                    }
                    SessionEvent::AudioConsumed { .. } => {}
                    SessionEvent::VideoConsumed {
                        user_id,
                        producer_id,
                        kind,
                    } => {
                        chat.state.update(cx, |state, cx| {
                            state.voice.video.on_video_consumed(
                                &user_id,
                                &producer_id,
                                video_kind(kind),
                            );
                            cx.notify();
                        });
                        if kind == MediaKind::Screen && chat.is_own_user(&user_id, cx) {
                            chat.set_screen_live(true, cx);
                        }
                    }
                    SessionEvent::ScreenShareAvailable {
                        user_id,
                        producer_id,
                        kind,
                    } => {
                        let watching = chat.state.update(cx, |state, cx| {
                            state.voice.video.on_screen_share_available(
                                &user_id,
                                &producer_id,
                                video_kind(kind),
                            );
                            cx.notify();
                            state.voice.video.is_watching(&user_id)
                        });
                        if kind == MediaKind::ScreenAudio && watching {
                            chat.consume_remote(producer_id, user_id, kind, cx);
                        }
                    }
                    SessionEvent::CameraOrientation {
                        user_id,
                        orientation,
                    } => {
                        chat.state.update(cx, |state, cx| {
                            state
                                .voice
                                .video
                                .set_camera_orientation(&user_id, orientation);
                            cx.notify();
                        });
                    }
                    SessionEvent::ProducerClosed { producer_id } => {
                        let closed = chat.state.update(cx, |state, cx| {
                            let self_id = state.current_user.as_ref().map(|user| user.id.clone());
                            let closed = state
                                .voice
                                .video
                                .on_producer_closed(&producer_id, self_id.as_deref());
                            cx.notify();
                            closed
                        });
                        chat.release_consumers(closed.release_producer_ids, cx);
                        if closed.own_screen_ended {
                            chat.set_screen_live(false, cx);
                            chat.state.update(cx, |state, cx| {
                                state.voice.clear_screen_share();
                                cx.notify();
                            });
                        }
                    }
                });
                if handled.is_err() {
                    return;
                }
            }
        }));
    }

    fn consume_remote(
        &mut self,
        producer_id: String,
        user_id: String,
        kind: MediaKind,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        let consuming = Tokio::spawn(cx, {
            let producer_id = producer_id.clone();
            let user_id = user_id.clone();
            async move { session.consume_producer(producer_id, user_id, kind).await }
        });
        cx.spawn(async move |chat, cx| {
            let _ = consuming.await;
            let _ = chat.update(cx, |chat, cx| {
                let stopped = chat.state.update(cx, |state, _cx| {
                    let video = &mut state.voice.video;
                    let stopped = !video.is_watching(&user_id);
                    if stopped {
                        video.on_producer_released(&producer_id);
                    }
                    stopped
                });
                if stopped {
                    chat.release_consumers(vec![producer_id], cx);
                }
            });
        })
        .detach();
    }

    fn release_consumers(&mut self, producer_ids: Vec<String>, cx: &mut Context<Self>) {
        if producer_ids.is_empty() {
            return;
        }
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        Tokio::spawn(cx, async move {
            for producer_id in producer_ids {
                session.release_consumer(&producer_id).await;
            }
        })
        .detach();
    }

    pub(crate) fn video_feed(&self, producer_id: &str) -> Option<VideoFeed> {
        self.current_voice_session(None)?.video_feed(producer_id)
    }

    pub(crate) fn watch_screen_share(
        &mut self,
        user_id: &str,
        source: WatchSource,
        cx: &mut Context<Self>,
    ) {
        let (producer_id, audio_producer_id) = {
            let state = self.state.read(cx);
            if state.current_user.as_ref().map(|user| user.id.as_str()) == Some(user_id)
                || state.voice.video.is_watching(user_id)
            {
                return;
            }
            let video = &state.voice.video;
            let Some(producer_id) = video.available_screen_share(user_id) else {
                return;
            };
            (
                producer_id.to_owned(),
                video
                    .available_screen_audio_share(user_id)
                    .map(str::to_owned),
            )
        };
        let Some(session) = self.current_voice_session(None) else {
            return;
        };
        let user = user_id.to_owned();
        let watching = Tokio::spawn(cx, {
            let producer_id = producer_id.clone();
            let audio_producer_id = audio_producer_id.clone();
            async move {
                session
                    .consume_producer(producer_id.clone(), user.clone(), MediaKind::Screen)
                    .await?;
                if let Some(audio_producer_id) = audio_producer_id {
                    session
                        .consume_producer(audio_producer_id, user, MediaKind::ScreenAudio)
                        .await?;
                }
                Ok::<(), mutualzz_voice::session::SessionError>(())
            }
        });
        let user_id = user_id.to_owned();
        self.voice_runtime.joining_streams.insert(user_id.clone());
        cx.notify();
        cx.spawn(async move |chat, cx| {
            let succeeded = matches!(watching.await, Ok(Ok(())));
            let _ = chat.update(cx, |chat, cx| {
                chat.voice_runtime.joining_streams.remove(&user_id);
                let watching = chat.state.update(cx, |state, cx| {
                    let video = &mut state.voice.video;
                    let watching = succeeded
                        && video.available_screen_share(&user_id) == Some(producer_id.as_str());
                    if watching {
                        video.mark_watching(&user_id, &producer_id);
                    } else {
                        video.on_producer_released(&producer_id);
                        if let Some(audio_producer_id) = &audio_producer_id {
                            video.on_producer_released(audio_producer_id);
                        }
                    }
                    if watching && let WatchSource::CallStage(channel_id) = &source {
                        state
                            .call_stage
                            .focus(channel_id, CallTile::new(&user_id, CallTileKind::Screen));
                    }
                    cx.notify();
                    watching
                });
                if watching {
                    return;
                }
                chat.toast_host.update(cx, |host, cx| {
                    host.show_error(t("chat:voice.errors.watchStreamFailed"), cx)
                });
                let mut released = vec![producer_id];
                released.extend(audio_producer_id);
                chat.release_consumers(released, cx);
            });
        })
        .detach();
    }

    fn is_own_user(&self, user_id: &str, cx: &App) -> bool {
        self.state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|user| user.id == user_id)
    }

    fn set_camera_live(&mut self, live: bool, cx: &mut Context<Self>) {
        if self
            .state
            .update(cx, |state, _cx| state.voice_set_camera_live(live))
        {
            self.schedule_video_state_sync(cx);
        }
    }

    fn set_screen_live(&mut self, live: bool, cx: &mut Context<Self>) {
        if self
            .state
            .update(cx, |state, _cx| state.voice_set_screen_live(live))
        {
            self.schedule_video_state_sync(cx);
        }
    }

    fn schedule_video_state_sync(&mut self, cx: &mut Context<Self>) {
        self.voice_runtime.video_state_sync = Some(cx.spawn(async move |chat, cx| {
            cx.background_executor().timer(VIDEO_STATE_SYNC_DELAY).await;
            let _ = chat.update(cx, |chat, cx| {
                chat.update_voice_state(cx, |state| state.voice_sync_video_state());
            });
        }));
    }

    fn update_call_stage(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut mutualzz_client::voice::CallStage),
    ) {
        self.state.update(cx, |state, cx| {
            update(&mut state.call_stage);
            cx.notify();
        });
        cx.notify();
    }

    pub(crate) fn notify_call_stage(&mut self, cx: &mut Context<Self>) {
        self.update_call_stage(cx, |_stage| {});
    }

    pub(crate) fn toggle_call_focus(
        &mut self,
        channel_id: &str,
        tile: CallTile,
        cx: &mut Context<Self>,
    ) {
        if self.state.read(cx).focused_call_tile(channel_id) == Some(&tile) {
            self.clear_call_focus(cx);
        } else {
            self.update_call_stage(cx, |stage| stage.focus(channel_id, tile));
        }
    }

    pub(crate) fn clear_call_focus(&mut self, cx: &mut Context<Self>) {
        self.update_call_stage(cx, |stage| stage.clear_focus());
    }

    pub(crate) fn toggle_call_strip(&mut self, cx: &mut Context<Self>) {
        self.update_call_stage(cx, |stage| stage.strip_visible = !stage.strip_visible);
    }

    pub(crate) fn hide_call_player(&mut self, cx: &mut Context<Self>) {
        self.update_call_stage(cx, |stage| stage.hide_player());
    }

    pub(crate) fn toggle_call_fullscreen(
        &mut self,
        channel_id: &str,
        tile: CallTile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.exit_call_fullscreen(window, cx) {
            return;
        }
        self.update_call_stage(cx, |stage| {
            stage.focus(channel_id, tile);
            stage.fullscreen = true;
        });
        self.voice_runtime.call_fullscreen = Some(CallFullscreen::Entering);
        if !window.is_fullscreen() {
            window.toggle_fullscreen();
        }
    }

    pub(crate) fn exit_call_fullscreen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.state.read(cx).call_stage.fullscreen {
            return false;
        }
        self.update_call_stage(cx, |stage| stage.fullscreen = false);
        self.leave_window_fullscreen(window);
        true
    }

    fn leave_window_fullscreen(&mut self, window: &mut Window) {
        if self.voice_runtime.call_fullscreen.take().is_some() && window.is_fullscreen() {
            window.toggle_fullscreen();
        }
    }

    pub(super) fn sync_call_stage(
        &mut self,
        page_visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open_channel_id = self
            .selected_channel_id
            .clone()
            .filter(|_channel_id| page_visible);
        let window_fullscreen = window.is_fullscreen();
        match self.voice_runtime.call_fullscreen {
            Some(CallFullscreen::Entering) if window_fullscreen => {
                self.voice_runtime.call_fullscreen = Some(CallFullscreen::Entered);
            }
            Some(CallFullscreen::Entered) if !window_fullscreen => {
                self.voice_runtime.call_fullscreen = None;
                self.state
                    .update(cx, |state, _cx| state.call_stage.fullscreen = false);
            }
            _ => {}
        }
        let changed = self.state.update(cx, |state, _cx| {
            let before = state.call_stage.clone();
            state.sync_call_stage(open_channel_id.as_deref());
            state.call_stage != before
        });
        if !self.state.read(cx).call_stage.fullscreen {
            self.leave_window_fullscreen(window);
        }
        if changed {
            cx.on_next_frame(window, |chat, _window, cx| chat.notify_call_stage(cx));
        }
    }

    pub(super) fn call_player_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (channel_id, tile) = {
            let (channel_id, tile) = self.state.read(cx).call_player()?;
            (channel_id.to_owned(), tile.clone())
        };
        let chat = cx.weak_entity();
        let mut data = self.call_stage_data(&channel_id, chat, cx);
        let tile = data
            .tiles
            .iter()
            .find(|candidate| candidate.tile == tile)
            .cloned()?;
        data.controls = None;
        data.focused = None;
        Some(floating_call_player(data, tile, window, cx))
    }

    pub(crate) fn call_stage_data(
        &self,
        channel_id: &str,
        chat: gpui::WeakEntity<Self>,
        cx: &App,
    ) -> CallStageData {
        let state = self.state.read(cx);
        let voice = &state.voice;
        let self_id = state
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
            .unwrap_or_default();
        let space_id = state
            .channels
            .get(channel_id)
            .and_then(|channel| channel.space_id.clone());
        let members = match space_id.as_deref() {
            Some(space_id) => {
                let known_members = state.known_space_members(space_id);
                self.voice_channel_members(space_id, channel_id, &known_members, cx)
            }
            None => Vec::new(),
        };
        let in_call = state.is_in_call(channel_id);
        let tiles: Vec<CallTileData> = state
            .call_tiles(channel_id)
            .into_iter()
            .map(|tile| {
                let member = members
                    .iter()
                    .find(|member| member.state.user_id == tile.user_id);
                self.call_tile_data(tile, member, &self_id, cx)
            })
            .collect();
        let own_state = state.voice_states.get(&self_id);
        let own_here =
            own_state.filter(|own_state| own_state.channel_id.as_deref() == Some(channel_id));
        let on_minecraft = own_here.is_some_and(|own_state| own_state.is_minecraft());
        let controls = in_call.then(|| CallControlsData {
            status: voice.status,
            joined_at: own_here.and_then(|own_state| own_state.joined_at),
            muted: voice.effective_self_mute(),
            space_muted: voice.space_mute,
            deafened: voice.effective_self_deaf(),
            space_deafened: voice.space_deaf,
            camera_on: voice.camera_enabled,
            sharing: voice.screen_share_enabled,
            stream_supports_audio: voice.screen_share_supports_audio,
            stream_audio_on: voice.screen_share_audio_enabled,
            soundboard: self.soundboard_picker_data(state, chat.clone()),
        });
        let join = if state.calls.is_ringing_for_me(channel_id, &self_id) {
            Some(CallJoin::Answer)
        } else if space_id.is_none() {
            Some(CallJoin::JoinCall)
        } else if on_minecraft {
            None
        } else {
            Some(CallJoin::JoinVoice)
        };
        CallStageData {
            channel_id: channel_id.to_owned(),
            space_id,
            tiles,
            focused: state.focused_call_tile(channel_id).cloned(),
            has_video: state.has_call_video(channel_id),
            strip_visible: state.call_stage.strip_visible,
            fullscreen: in_call && state.call_stage.fullscreen,
            controls,
            join,
            rest: self.rest.clone(),
            chat,
        }
    }

    fn call_tile_data(
        &self,
        tile: CallTile,
        member: Option<&VoiceChannelMember>,
        self_id: &str,
        cx: &App,
    ) -> CallTileData {
        let state = self.state.read(cx);
        let voice = &state.voice;
        let user_id = tile.user_id.as_str();
        let is_self = user_id == self_id;
        let is_participant = tile.kind == CallTileKind::Participant;
        let user = member
            .and_then(|member| member.user.clone())
            .or_else(|| state.users.get(user_id).cloned())
            .or_else(|| state.current_user.clone().filter(|_user| is_self));
        let voice_state = state
            .voice_states
            .get(user_id)
            .filter(|_voice_state| is_participant);
        let space_muted = voice_state.is_some_and(|voice_state| voice_state.space_mute);
        let space_deafened = voice_state.is_some_and(|voice_state| voice_state.space_deaf);
        let screen = (tile.kind == CallTileKind::Screen).then(|| {
            let feed = (is_self || voice.video.is_watching(user_id))
                .then(|| voice.video.screen_producer(user_id))
                .flatten()
                .and_then(|producer_id| self.video_feed(producer_id));
            match feed {
                Some(feed) => CallScreen::Showing(feed),
                None if is_self => CallScreen::Starting,
                None => CallScreen::Available {
                    joining: self.voice_runtime.joining_streams.contains(user_id),
                },
            }
        });
        let camera_feed = if !is_participant {
            None
        } else if is_self {
            self.voice_runtime.local_camera_preview.clone()
        } else {
            voice
                .video
                .camera_producer(user_id)
                .and_then(|producer_id| self.video_feed(producer_id))
        };
        CallTileData {
            display_name: member
                .map(|member| member.display_name.clone())
                .or_else(|| user.as_ref().map(|user| user.display_name().to_owned()))
                .unwrap_or_else(|| t("chat:deletedUser")),
            name_style: member
                .and_then(|member| member.name_style.clone())
                .or_else(|| {
                    user.as_ref()
                        .and_then(|user| user.display_name_style.clone())
                }),
            accent: user
                .as_ref()
                .and_then(|user| user.accent_color.as_deref())
                .and_then(mutualzz_ui_core::parse_color),
            speaking: is_participant
                && (voice.is_user_speaking(user_id) && !(is_self && voice.effective_self_mute())
                    || sound_store::is_user_playing_sound(user_id, cx)),
            connecting: is_participant
                && is_self
                && voice.status == mutualzz_client::voice::VoiceConnectionStatus::Connecting,
            muted: is_participant
                && if is_self {
                    voice.effective_self_mute()
                } else {
                    space_muted || voice_state.is_some_and(|voice_state| voice_state.self_mute)
                },
            space_muted,
            deafened: is_participant
                && if is_self {
                    voice.effective_self_deaf()
                } else {
                    space_deafened || voice_state.is_some_and(|voice_state| voice_state.self_deaf)
                },
            space_deafened,
            minecraft: voice_state.is_some_and(|voice_state| voice_state.is_minecraft()),
            mobile_client: voice_state
                .is_some_and(|voice_state| voice_state.client.as_deref() == Some("mobile")),
            live: tile.kind == CallTileKind::Screen
                || voice_state.is_some_and(|voice_state| voice_state.self_stream)
                    && !state.is_user_screen_sharing(user_id),
            has_stream_audio: voice.video.available_screen_audio_share(user_id).is_some(),
            camera_orientation: voice.video.camera_orientation(user_id),
            menu_target: user.clone().map(|user| UserMenuTarget {
                user,
                inside_dms: false,
                space_member: member.and_then(|member| member.menu_member.clone()),
            }),
            member_avatar: member.and_then(|member| member.member_avatar.clone()),
            member_cosmetics: member.and_then(|member| member.member_cosmetics.clone()),
            is_self,
            camera_feed,
            screen,
            user,
            tile,
        }
    }

    pub(crate) fn stop_watching_screen_share(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let released = self.state.update(cx, |state, cx| {
            if state.current_user.as_ref().map(|user| user.id.as_str()) == Some(user_id) {
                return Vec::new();
            }
            cx.notify();
            state.voice.video.stop_watching(user_id)
        });
        self.release_consumers(released, cx);
    }

    pub(crate) fn apply_call_effects(&mut self, effects: Vec<CallEffect>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                CallEffect::Request(request) => self.send_call_request(*request, cx),
                CallEffect::SendCancel { call_id } => {
                    let _ = self.gateway_commands.send(GatewayCommand::Request {
                        opcode: mutualzz_protocol::Opcode::CallRespond,
                        nonce: mutualzz_client::generate_snowflake(),
                        fields: serde_json::json!({ "callId": call_id, "action": "cancel" }),
                    });
                }
                CallEffect::ResolveChannel { channel_id } => {
                    if !self.resolving_channels.insert(channel_id.clone()) {
                        continue;
                    }
                    let rest = self.rest.clone();
                    cx.spawn(async move |chat, cx| {
                        let channel = rest.get_channel(&channel_id).await;
                        chat.update(cx, |chat, cx| {
                            chat.resolving_channels.remove(&channel_id);
                            match channel {
                                Ok(channel) => chat.state.update(cx, |state, cx| {
                                    if !state.channels.contains_key(&channel.id) {
                                        state.add_channel(channel);
                                    }
                                    cx.notify();
                                }),
                                Err(error) => {
                                    eprintln!(
                                        "failed to resolve call channel {channel_id}: {error:#}"
                                    )
                                }
                            }
                        })
                    })
                    .detach();
                }
                CallEffect::RemoteCallEnded { .. }
                | CallEffect::RemoveVoiceState { .. }
                | CallEffect::RemoveChannelVoiceStates { .. } => {}
            }
        }
    }

    pub(crate) fn selected_voice_channel(&self, cx: &App) -> Option<(String, String)> {
        let channel_id = self.selected_channel_id.as_deref()?;
        let channel = self.state.read(cx).channels.get(channel_id)?;
        (channel.channel_type == mutualzz_protocol::ChannelType::Voice)
            .then(|| {
                channel
                    .space_id
                    .clone()
                    .map(|space_id| (space_id, channel.id.clone()))
            })
            .flatten()
    }

    pub(crate) fn voice_stage_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view = self.voice_view_element(window, cx)?;
        if !self.voice_chat_open {
            return Some(
                div()
                    .flex()
                    .flex_1()
                    .size_full()
                    .min_w_0()
                    .child(view)
                    .into_any_element(),
            );
        }
        let chat_width = cx.global::<AppStore>().voice_chat_width;
        let resize_bar = {
            use crate::components::panel_resize_bar::{
                PanelResizeBarProps, ResizeEdge, panel_resize_bar,
            };
            panel_resize_bar(
                PanelResizeBarProps {
                    id: "voice-chat-resize".into(),
                    edge: ResizeEdge::Left,
                    width: chat_width,
                    disabled: false,
                    measure_parent: true,
                    on_resize: std::rc::Rc::new(|width, cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.set_voice_chat_width(width)
                        });
                    }),
                    on_reset: Some(std::rc::Rc::new(|cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.reset_voice_chat_width();
                            store.save();
                        });
                    })),
                    on_finish: std::rc::Rc::new(|cx| cx.global::<AppStore>().save()),
                },
                window,
                cx,
            )
        };
        let panel = mutualzz_ui::paper(
            mutualzz_ui::PaperProps {
                elevation: crate::components::paper::embossed(3, 0),
                ..mutualzz_ui::PaperProps::default()
            },
            cx,
        )
        .flex_col()
        .flex_none()
        .relative()
        .min_w_0()
        .w(px(chat_width))
        .max_w(gpui::relative(0.5))
        .h_full()
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .children(self.message_pane.clone())
        .child(resize_bar);
        Some(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .size_full()
                .min_w_0()
                .child(view)
                .child(panel)
                .into_any_element(),
        )
    }

    pub(crate) fn voice_view_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::components::views::voice_channel_view::{VoiceViewData, voice_channel_view};

        let (space_id, channel_id) = self.selected_voice_channel(cx)?;
        let state = self.state.read(cx);
        let channel = state.channels.get(&channel_id)?;
        let channel_name = channel.name.clone().unwrap_or_default();
        let channel_type = channel.channel_type;
        let custom_icon = crate::components::channel::channel_icon::channel_custom_icon(
            channel, state, &self.rest,
        );
        let self_on_minecraft = state
            .current_user
            .as_ref()
            .and_then(|user| state.voice_states.get(&user.id))
            .is_some_and(|own_state| {
                own_state.is_minecraft()
                    && own_state.channel_id.as_deref() == Some(channel_id.as_str())
            });
        crate::stores::space_event_queries::ensure_space_events(&self.rest, &space_id, cx);
        let live_event_bar = crate::stores::space_event_queries::space_events(&space_id, cx)
            .and_then(|events| {
                events.into_iter().find(|event| {
                    event.channel_id.as_deref() == Some(channel_id.as_str())
                        && mutualzz_client::space_events::is_live(event)
                })
            })
            .map(|event| {
                let bar_space_id = space_id.clone();
                crate::components::space_events::space_event_live_bar::space_event_live_bar(
                    event.name.clone(),
                    move |window, cx| {
                        crate::routes::authenticated::open_space_events(
                            &bar_space_id,
                            Some(&event.id),
                            window,
                            cx,
                        )
                    },
                    cx,
                )
            });
        let chat = cx.weak_entity();
        let stage = self.call_stage_data(&channel_id, chat.clone(), cx);
        let join_chat = chat.clone();
        let join_space = space_id.clone();
        let join_channel = channel_id.clone();
        let invite_chat = chat.clone();
        Some(voice_channel_view(
            VoiceViewData {
                channel_name,
                channel_type,
                custom_icon,
                stage,
                self_on_minecraft,
                live_event_bar,
                show_chat: self.voice_chat_open,
                on_join: Rc::new(move |_window, cx| {
                    let _ = join_chat.update(cx, |chat, cx| {
                        chat.join_voice(Some(join_space.clone()), join_channel.clone(), cx)
                    });
                }),
                on_invite: Rc::new(move |_window, cx| {
                    let _ = invite_chat.update(cx, |chat, cx| {
                        chat.open_space_invite(space_id.clone(), Some(channel_id.clone()), cx)
                    });
                }),
                on_open_chat: Rc::new(move |_window, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.voice_chat_open = true;
                        cx.notify();
                    });
                }),
            },
            window,
            cx,
        ))
    }

    pub(super) fn voice_channel_members(
        &self,
        space_id: &str,
        channel_id: &str,
        known_members: &[KnownSpaceMember],
        cx: &App,
    ) -> Vec<VoiceChannelMember> {
        let state = self.state.read(cx);
        let own_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
        let space = state.spaces.iter().find(|space| space.id == space_id);
        state
            .voice_states
            .by_channel(channel_id)
            .into_iter()
            .filter_map(|voice_state| {
                let known = known_members
                    .iter()
                    .find(|member| member.user_id == voice_state.user_id);
                let user = known
                    .and_then(|member| member.user.clone())
                    .or_else(|| state.users.get(&voice_state.user_id).cloned());
                if known.is_none() && user.is_none() {
                    return None;
                }
                let display_name = known
                    .map(KnownSpaceMember::display_name)
                    .filter(|name| !name.is_empty())
                    .or_else(|| user.as_ref().map(|user| user.display_name().to_owned()))
                    .unwrap_or_else(|| t("chat:deletedUser"));
                let role_color = known.zip(space).and_then(|(member, space)| {
                    mutualzz_client::highest_role(
                        space,
                        member.role_ids.iter().map(String::as_str),
                    )?
                    .color
                    .clone()
                });
                let menu_member = known.map(|member| MenuSpaceMember {
                    space_id: space_id.to_owned(),
                    nickname: member.nickname.clone(),
                    role_ids: member.role_ids.clone(),
                });
                let is_own = own_user_id == Some(voice_state.user_id.as_str());
                let subtle = is_own
                    && state.voice.session_id.as_deref() != Some(voice_state.session_id.as_str());
                let can_drag = !subtle
                    && menu_member.as_ref().is_some_and(|space_member| {
                        super::user_menu::member_permission(
                            self,
                            &voice_state.user_id,
                            space_member,
                            mutualzz_client::permissions::PERMISSION_MOVE_MEMBERS,
                            cx,
                        )
                    });
                let video_on = voice_state.self_video
                    || if is_own {
                        state.voice.camera_live
                    } else {
                        state
                            .voice
                            .video
                            .camera_producer(&voice_state.user_id)
                            .is_some()
                    };
                let screen_on =
                    voice_state.self_stream || state.is_user_screen_sharing(&voice_state.user_id);
                let name_style = state
                    .known_member_name_style(space_id, &voice_state.user_id)
                    .cloned()
                    .or_else(|| {
                        user.as_ref()
                            .and_then(|user| user.display_name_style.clone())
                    });
                Some(VoiceChannelMember {
                    subtle,
                    video_on,
                    screen_on,
                    can_drag,
                    speaking: state.voice.is_user_speaking(&voice_state.user_id)
                        && !(is_own && state.voice.effective_self_mute())
                        || sound_store::is_user_playing_sound(&voice_state.user_id, cx),
                    state: voice_state.clone(),
                    user,
                    display_name,
                    name_style,
                    role_color,
                    menu_member,
                    member_avatar: state
                        .known_member_avatar(space_id, &voice_state.user_id)
                        .map(str::to_owned),
                    member_cosmetics: state
                        .known_member_cosmetics(space_id, &voice_state.user_id)
                        .cloned(),
                })
            })
            .collect()
    }
}

fn show_video_limit_error(error: &SessionError, cx: &mut App) {
    if error.is_video_limit() {
        crate::components::toast::show_error(t("chat:voice.errors.tooManyVideos"), cx);
    }
}

fn show_camera_error(error: &SessionError, cx: &mut App) {
    if error.is_video_limit() {
        show_video_limit_error(error, cx);
        return;
    }
    crate::components::toast::show_error(t("chat:voice.errors.cameraFailed"), cx);
}

fn video_kind(kind: MediaKind) -> mutualzz_client::voice::VideoKind {
    match kind {
        MediaKind::Screen => mutualzz_client::voice::VideoKind::Screen,
        MediaKind::ScreenAudio => mutualzz_client::voice::VideoKind::ScreenAudio,
        MediaKind::Audio | MediaKind::Camera => mutualzz_client::voice::VideoKind::Camera,
    }
}

fn drop_capture(capture: mutualzz_voice::camera::CameraCapture, cx: &mut App) {
    Tokio::spawn(cx, async move {
        let _ = tokio::task::spawn_blocking(move || drop(capture)).await;
    })
    .detach();
}
