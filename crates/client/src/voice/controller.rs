use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    VOICE_CLIENT_MINECRAFT, VoiceChannelEffectSendPayload, VoiceServerUpdatePayload, VoiceState,
};
use serde_json::Value;

use super::{
    VoiceConnectionStatus, VoiceCredentials, VoiceInputMode, VoiceStateTransition, VoiceTarget,
};
use crate::permissions::{PERMISSION_USE_VAD, PERMISSION_VIEW_CHANNEL, has_permission};
use crate::state::ClientState;

const REASON_SUPERSEDED: &str = "superseded";
const REASON_SUPERSEDED_BY_MINECRAFT: &str = "Superseded by Minecraft voice";
const REASON_MOVED: &str = "Moved to another voice channel";
const REASON_TEARDOWN: &str = "teardown";
const CLOSE_CODE_SUPERSEDED: u16 = 4000;
const JOIN_ERROR_CHANNEL_FULL: &str = "channelFull";

#[derive(Debug, Clone, PartialEq)]
pub enum VoiceEffect {
    SendStateUpdate(Value),
    StartJoinTimeout,
    ClearJoinTimeout,
    StartKeepAlive,
    StopKeepAlive,
    Teardown,
    Connect {
        generation: u64,
        credentials: VoiceCredentials,
        self_mute: bool,
        self_deaf: bool,
        space_mute: bool,
        push_to_talk: bool,
    },
    StartMic {
        generation: u64,
    },
    ApplyMute {
        self_mute: bool,
        self_deaf: bool,
        space_mute: bool,
        mic_test: bool,
    },
    RestartMic,
    SetPushToTalkPressed(bool),
    PlaySound(VoiceSound),
    PlaySoundboardSound(VoiceChannelEffectSendPayload),
    SaveSettings(Value),
    ShowSpaceModerated(SpaceModeration),
    ShowError(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSound {
    MuteOn,
    MuteOff,
    DeafenOn,
    DeafenOff,
    CallDisconnect,
    CallDecline,
    UserJoin,
    UserLeave,
    PttStart,
    PttStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceModeration {
    Muted,
    Deafened,
}

impl ClientState {
    pub fn take_voice_effects(&mut self) -> Vec<VoiceEffect> {
        std::mem::take(&mut self.pending_voice_effects)
    }

    pub(crate) fn on_voice_channel_effect_send(&mut self, payload: VoiceChannelEffectSendPayload) {
        if self.voice.status != VoiceConnectionStatus::Connected
            || self.voice.current_channel_id() != Some(payload.channel_id.as_str())
            || self.voice.effective_self_deaf()
        {
            return;
        }
        self.push_voice_effect(VoiceEffect::PlaySoundboardSound(payload));
    }

    pub(crate) fn own_user_id(&self) -> Option<String> {
        self.current_user.as_ref().map(|user| user.id.clone())
    }

    fn own_voice_state(&self) -> Option<&VoiceState> {
        let user_id = self.current_user.as_ref()?.id.as_str();
        self.voice_states.get(user_id)
    }

    pub(crate) fn push_voice_effect(&mut self, effect: VoiceEffect) {
        if effect == VoiceEffect::Teardown {
            self.voice.clear_speaking();
            self.voice.video.clear();
            self.voice.camera_live = false;
            self.voice.screen_live = false;
        }
        self.pending_voice_effects.push(effect);
    }

    pub fn voice_apply_levels(&mut self, levels: &[(String, f32)], now: i64) -> bool {
        let self_user_id = self.own_user_id();
        let push_to_talk = self.effective_voice_input_mode() == VoiceInputMode::PushToTalk;
        self.voice.apply_levels(
            levels,
            self_user_id.as_deref(),
            push_to_talk,
            self.voice
                .speaking_threshold
                .unwrap_or(super::AUTO_SPEAKING_THRESHOLD),
            now,
        )
    }

    pub fn can_use_vad_in_current_channel(&self) -> bool {
        let Some(channel) = self
            .voice
            .current_channel_id()
            .and_then(|channel_id| self.channels.get(channel_id))
        else {
            return true;
        };
        let Some(space_id) = channel.space_id.as_deref() else {
            return true;
        };
        if self.own_space_member(space_id).is_none() {
            return true;
        }
        self.own_channel_permissions(&channel.id)
            .is_none_or(|bits| {
                has_permission(bits, PERMISSION_VIEW_CHANNEL)
                    && has_permission(bits, PERMISSION_USE_VAD)
            })
    }

    pub fn effective_voice_input_mode(&self) -> VoiceInputMode {
        if self.can_use_vad_in_current_channel() {
            self.voice.input_mode
        } else {
            VoiceInputMode::PushToTalk
        }
    }

    pub fn voice_push_to_talk_down(&mut self) -> bool {
        if self.effective_voice_input_mode() != VoiceInputMode::PushToTalk
            || self.voice.target.is_none()
        {
            return false;
        }
        self.voice.push_to_talk_active = true;
        self.push_voice_effect(VoiceEffect::SetPushToTalkPressed(true));
        self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::PttStart));
        true
    }

    pub fn voice_push_to_talk_up(&mut self) {
        if self.effective_voice_input_mode() != VoiceInputMode::PushToTalk {
            return;
        }
        self.voice.push_to_talk_active = false;
        self.push_voice_effect(VoiceEffect::SetPushToTalkPressed(false));
        self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::PttStop));
    }

    pub fn voice_push_to_talk_blur(&mut self) {
        if !self.voice.push_to_talk_active {
            return;
        }
        self.voice.push_to_talk_active = false;
        self.push_voice_effect(VoiceEffect::SetPushToTalkPressed(false));
    }

    pub(crate) fn play_remote_voice_member_sound(&mut self, transition: &VoiceStateTransition) {
        let is_remote = self
            .own_user_id()
            .is_some_and(|user_id| user_id != transition.user_id);
        if !is_remote || self.voice.status != VoiceConnectionStatus::Connected {
            return;
        }
        let Some(my_channel_id) = self
            .voice
            .target
            .as_ref()
            .map(|target| target.channel_id.clone())
        else {
            return;
        };
        let was_in_mine = transition.previous_channel_id.as_deref() == Some(my_channel_id.as_str());
        let now_in_mine = transition.channel_id.as_deref() == Some(my_channel_id.as_str());
        if was_in_mine && !now_in_mine {
            self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::UserLeave));
        } else if !was_in_mine && now_in_mine {
            self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::UserJoin));
        }
    }

    fn send_voice_state_update(&mut self, refresh_rtc: bool) {
        let payload = self.voice.voice_state_update(refresh_rtc);
        self.push_voice_effect(VoiceEffect::SendStateUpdate(payload));
    }

    fn apply_voice_mute(&mut self) {
        let effect = VoiceEffect::ApplyMute {
            self_mute: self.voice.self_mute,
            self_deaf: self.voice.self_deaf,
            space_mute: self.voice.space_mute,
            mic_test: self.voice.mic_test_isolation.is_some(),
        };
        self.push_voice_effect(effect);
    }

    fn restore_mic_test_isolation(&mut self) {
        if let Some((self_mute, self_deaf)) = self.voice.mic_test_isolation.take() {
            self.voice.self_mute = self_mute;
            self.voice.self_deaf = self_deaf;
        }
    }

    pub(crate) fn abort_and_teardown(&mut self) {
        self.restore_mic_test_isolation();
        self.voice.next_generation();
        self.push_voice_effect(VoiceEffect::Teardown);
    }

    fn clear_local_voice_state_for_me(&mut self) {
        if let Some(user_id) = self.own_user_id() {
            self.voice_states.remove(&user_id);
        }
    }

    pub fn voice_join(&mut self, target: VoiceTarget) {
        let preferences = self.voice_preferences;
        let Some(teardown_previous) = self.voice.join(target, preferences) else {
            return;
        };
        if teardown_previous {
            self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
            self.abort_and_teardown();
            self.push_voice_effect(VoiceEffect::StopKeepAlive);
            self.voice.camera_enabled = false;
            self.voice.clear_screen_share();
        }
        self.voice.disconnect_banner = None;
        self.apply_voice_mute();
        self.push_voice_effect(VoiceEffect::StartJoinTimeout);
        self.send_voice_state_update(true);
    }

    pub(crate) fn on_voice_server_update(&mut self, payload: VoiceServerUpdatePayload) {
        let accepted = {
            let calls = &self.calls;
            self.voice.should_accept_server_update(
                &payload,
                self.gateway_session_id.as_deref(),
                self.own_voice_state(),
                |channel_id| calls.get(channel_id).is_some(),
            )
        };
        if !accepted {
            return;
        }
        if self.voice.accept_server_update(&payload).is_none() {
            self.voice_fail(t("chat:voice.errors.notConfigured"), true);
            return;
        }
        self.push_voice_effect(VoiceEffect::StartJoinTimeout);
        self.start_voice_connection();
    }

    fn start_voice_connection(&mut self) {
        let Some(credentials) = self.voice.pending.clone() else {
            self.voice_fail(t("chat:voice.errors.credentialsMissing"), true);
            return;
        };
        self.abort_and_teardown();
        self.voice.status = VoiceConnectionStatus::Connecting;
        self.voice.error = None;
        let effect = VoiceEffect::Connect {
            generation: self.voice.generation(),
            credentials,
            self_mute: self.voice.self_mute,
            self_deaf: self.voice.self_deaf,
            space_mute: self.voice.space_mute,
            push_to_talk: self.effective_voice_input_mode() == VoiceInputMode::PushToTalk,
        };
        self.push_voice_effect(effect);
    }

    pub fn voice_connected(&mut self, generation: u64) -> bool {
        if generation != self.voice.generation() {
            return false;
        }
        self.voice.mark_connected();
        self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
        self.push_voice_effect(VoiceEffect::StartKeepAlive);
        self.push_voice_effect(VoiceEffect::StartMic { generation });
        true
    }

    pub fn voice_connect_failed(&mut self, generation: u64, message: String) {
        if generation != self.voice.generation() {
            return;
        }
        self.voice_fail(message, true);
    }

    pub fn voice_join_timed_out(&mut self) {
        if self.voice.status == VoiceConnectionStatus::Connecting {
            self.voice_fail(t("chat:voice.errors.timedOut"), true);
        }
    }

    fn voice_fail(&mut self, message: String, notify_server: bool) {
        self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
        let failed_target = self.voice.fail(message);
        self.push_voice_effect(VoiceEffect::Teardown);
        self.push_voice_effect(VoiceEffect::StopKeepAlive);
        self.clear_local_voice_state_for_me();
        if notify_server {
            let mut payload = self.voice.voice_state_update(false);
            payload["spaceId"] = failed_target
                .as_ref()
                .and_then(|target| target.space_id.clone())
                .map(Value::String)
                .unwrap_or(Value::Null);
            self.push_voice_effect(VoiceEffect::SendStateUpdate(payload));
        }
        if let Some(target) = failed_target.filter(|target| target.space_id.is_none()) {
            self.call_end_on_join_fail(&target.channel_id);
        }
    }

    pub fn voice_leave(&mut self) {
        let minecraft_owns_session = self.own_voice_state().is_some_and(|state| {
            state.client.as_deref() == Some(VOICE_CLIENT_MINECRAFT) && state.channel_id.is_some()
        });
        self.restore_mic_test_isolation();
        let leave = self.voice.leave(minecraft_owns_session);
        self.voice.disconnect_banner = None;
        let Some(leave) = leave else {
            return;
        };
        self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
        self.push_voice_effect(VoiceEffect::Teardown);
        self.push_voice_effect(VoiceEffect::StopKeepAlive);
        if !leave.clear_own_state {
            return;
        }
        self.clear_local_voice_state_for_me();
        if let Some(channel_id) = leave.dm_call_channel_id.as_deref() {
            self.call_end_on_voice_leave(channel_id);
        }
        if leave.play_disconnect {
            self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::CallDisconnect));
        }
        if leave.notify_server {
            self.send_voice_state_update(false);
        }
    }

    pub fn voice_toggle_mute(&mut self) {
        if self.voice.space_mute {
            self.push_voice_effect(VoiceEffect::ShowSpaceModerated(SpaceModeration::Muted));
            return;
        }
        self.voice_set_mute(!self.voice.self_mute);
    }

    pub fn voice_toggle_deafen(&mut self) {
        if self.voice.space_deaf {
            self.push_voice_effect(VoiceEffect::ShowSpaceModerated(SpaceModeration::Deafened));
            return;
        }
        self.voice_set_deaf(!self.voice.self_deaf);
    }

    fn save_voice_preferences(&mut self, self_mute: Option<bool>, self_deaf: Option<bool>) {
        let mut patch = serde_json::Map::new();
        if let Some(self_mute) = self_mute {
            self.voice_preferences.self_mute = self_mute;
            patch.insert("preferredSelfMute".to_owned(), Value::Bool(self_mute));
        }
        if let Some(self_deaf) = self_deaf {
            self.voice_preferences.self_deaf = self_deaf;
            patch.insert("preferredSelfDeaf".to_owned(), Value::Bool(self_deaf));
        }
        self.push_voice_effect(VoiceEffect::SaveSettings(Value::Object(patch)));
    }

    pub fn voice_set_mute(&mut self, value: bool) {
        if self.voice.space_mute || self.voice.space_deaf {
            return;
        }
        if self.voice.self_deaf && !value {
            self.voice.self_deaf = false;
            self.voice.self_mute = false;
            self.save_voice_preferences(Some(false), Some(false));
            self.send_voice_state_update(false);
            self.apply_voice_mute();
            self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::DeafenOff));
            return;
        }
        if self.voice.self_mute == value {
            return;
        }
        self.voice.self_mute = value;
        self.save_voice_preferences(Some(value), None);
        self.send_voice_state_update(false);
        self.apply_voice_mute();
        self.push_voice_effect(VoiceEffect::PlaySound(if value {
            VoiceSound::MuteOn
        } else {
            VoiceSound::MuteOff
        }));
    }

    pub fn voice_set_deaf(&mut self, value: bool) {
        if self.voice.space_deaf || self.voice.self_deaf == value {
            return;
        }
        self.voice.self_deaf = value;
        if value {
            self.voice.self_mute = true;
        }
        self.save_voice_preferences(value.then_some(true), Some(value));
        self.send_voice_state_update(false);
        self.apply_voice_mute();
        self.push_voice_effect(VoiceEffect::PlaySound(if value {
            VoiceSound::DeafenOn
        } else {
            VoiceSound::DeafenOff
        }));
    }

    pub fn voice_begin_mic_test_isolation(&mut self) {
        if self.voice.status != VoiceConnectionStatus::Connected
            || self.voice.mic_test_isolation.is_some()
        {
            return;
        }
        self.voice.mic_test_isolation = Some((self.voice.self_mute, self.voice.self_deaf));
        self.voice.self_mute = true;
        self.voice.self_deaf = true;
        self.apply_voice_mute();
        if let Some(user_id) = self.own_user_id() {
            self.voice.speaking_users.remove(&user_id);
        }
        self.send_voice_state_update(false);
    }

    pub fn voice_end_mic_test_isolation(&mut self) {
        let Some((self_mute, self_deaf)) = self.voice.mic_test_isolation.take() else {
            return;
        };
        self.voice.self_deaf = self_deaf;
        self.voice.self_mute = self_mute;
        self.apply_voice_mute();
        self.send_voice_state_update(false);
    }

    pub fn voice_set_camera_live(&mut self, live: bool) -> bool {
        std::mem::replace(&mut self.voice.camera_live, live) != live
    }

    pub fn voice_set_screen_live(&mut self, live: bool) -> bool {
        std::mem::replace(&mut self.voice.screen_live, live) != live
    }

    pub fn voice_sync_video_state(&mut self) {
        if self.voice.status == VoiceConnectionStatus::Connected {
            self.send_voice_state_update(false);
        }
    }

    pub fn voice_keep_alive(&mut self) {
        self.send_voice_state_update(false);
    }

    pub fn voice_mic_failed(&mut self) {
        self.voice.self_mute = true;
        self.apply_voice_mute();
        self.send_voice_state_update(false);
    }

    pub fn voice_socket_closed(&mut self, code: Option<u16>, reason: String) {
        let mut reason = if !reason.is_empty() {
            reason
        } else if let Some(code) = code {
            format!("code {code}")
        } else {
            t("chat:voice.errors.disconnected")
        };
        let moved_channel = t("chat:voice.errors.movedChannel");
        if self.voice.channel_switch_in_progress
            && (reason == REASON_SUPERSEDED
                || reason == REASON_SUPERSEDED_BY_MINECRAFT
                || reason == REASON_MOVED
                || reason == moved_channel
                || reason == REASON_TEARDOWN)
        {
            return;
        }
        if reason == REASON_MOVED {
            self.voice.channel_switch_in_progress = true;
            self.voice.status = VoiceConnectionStatus::Connecting;
            self.voice.error = None;
            self.abort_and_teardown();
            self.push_voice_effect(VoiceEffect::StopKeepAlive);
            self.push_voice_effect(VoiceEffect::StartJoinTimeout);
            return;
        }
        let different_device = t("chat:voice.errors.differentDevice");
        if reason == REASON_SUPERSEDED || reason == REASON_SUPERSEDED_BY_MINECRAFT {
            reason = different_device.clone();
        }
        let target = self.voice.target.clone();
        let reason_lower = reason.to_lowercase();
        let is_superseded = reason == different_device
            || reason_lower.contains("superseded")
            || reason_lower.contains("minecraft")
            || code == Some(CLOSE_CODE_SUPERSEDED);
        let can_auto_rejoin = !is_superseded
            && self.voice.status == VoiceConnectionStatus::Connected
            && self.voice.gateway_ready
            && target.as_ref().is_some_and(|target| {
                target.space_id.is_some() || self.calls.get(&target.channel_id).is_some()
            });

        self.voice.error = (!can_auto_rejoin).then(|| reason.clone());
        if can_auto_rejoin {
            self.voice.disconnect_banner = None;
        } else {
            self.voice.status = VoiceConnectionStatus::Idle;
            self.voice.disconnect_banner = Some(t_args(
                "chat:voice.errors.disconnectedFrom",
                &[("reason", &reason)],
            ));
            self.voice.disconnected_from = target.clone();
            self.voice.target = None;
        }
        self.abort_and_teardown();
        self.push_voice_effect(VoiceEffect::StopKeepAlive);
        if can_auto_rejoin {
            self.reconnect_voice();
        } else {
            self.clear_local_voice_state_for_me();
        }
    }

    fn reconnect_voice(&mut self) {
        if self.voice.target.is_none() {
            return;
        }
        self.voice.status = VoiceConnectionStatus::Connecting;
        self.voice.error = None;
        self.voice.disconnect_banner = None;
        self.push_voice_effect(VoiceEffect::StartJoinTimeout);
        let has_credentials = self
            .voice
            .pending
            .as_ref()
            .is_some_and(|credentials| !credentials.endpoint.trim().is_empty());
        if has_credentials {
            self.start_voice_connection();
        } else {
            self.send_voice_state_update(true);
        }
    }

    pub fn clear_voice_disconnect_banner(&mut self) {
        self.voice.disconnect_banner = None;
    }

    pub(crate) fn sync_self_from_voice_state(&mut self, state: &VoiceState) {
        if self.own_user_id().as_deref() != Some(state.user_id.as_str()) {
            return;
        }
        let preferences = self.voice_preferences;
        let restart_mic = self.voice.sync_own_state(state, preferences);
        self.apply_voice_mute();
        if restart_mic {
            self.push_voice_effect(VoiceEffect::RestartMic);
        }
    }

    pub(crate) fn voice_join_error(&mut self, state: &VoiceState, data: &Value) -> Option<String> {
        let is_full =
            data.get("joinError").and_then(Value::as_str) == Some(JOIN_ERROR_CHANNEL_FULL);
        if !is_full || self.own_user_id().as_deref() != Some(state.user_id.as_str()) {
            return None;
        }
        let message = t("chat:voice.errors.channelFull");
        self.push_voice_effect(VoiceEffect::ShowError(message.clone()));
        Some(message)
    }

    pub(crate) fn on_own_voice_state_update(
        &mut self,
        state: &VoiceState,
        join_error: Option<String>,
    ) {
        if self.own_user_id().as_deref() != Some(state.user_id.as_str()) {
            return;
        }
        if state.client.as_deref() == Some(VOICE_CLIENT_MINECRAFT)
            && state.channel_id.is_some()
            && (self.voice.target.is_some() || self.voice.is_active())
        {
            self.push_voice_effect(VoiceEffect::Teardown);
            self.push_voice_effect(VoiceEffect::StopKeepAlive);
            self.voice.yield_to_minecraft();
        }
        if state.channel_id.is_none() && self.voice.status == VoiceConnectionStatus::Connecting {
            let message = join_error.unwrap_or_else(|| t("chat:voice.errors.unableToJoin"));
            self.voice_fail(message, false);
        }
    }

    pub(crate) fn on_voice_remote_call_ended(&mut self, channel_id: &str) {
        let Some(play_disconnect) = self.voice.remote_call_ended(channel_id) else {
            return;
        };
        self.voice.disconnect_banner = None;
        self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
        self.push_voice_effect(VoiceEffect::Teardown);
        self.push_voice_effect(VoiceEffect::StopKeepAlive);
        self.clear_local_voice_state_for_me();
        if play_disconnect {
            self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::CallDisconnect));
        }
    }

    pub fn voice_gateway_disconnected(&mut self) {
        self.voice.gateway_ready = false;
        self.push_voice_effect(VoiceEffect::StopKeepAlive);
    }

    pub(crate) fn voice_gateway_reconnected(&mut self) {
        self.voice.gateway_ready = true;
        let Some(self_id) = self.own_user_id() else {
            return;
        };
        let own_state = self.voice_states.get(&self_id).cloned();
        if self.voice.target.is_none() {
            if let Some(own_state) = own_state.as_ref()
                && let Some(channel_id) = own_state.channel_id.as_deref()
                && own_state.space_id.is_none()
                && own_state.client.as_deref() != Some(VOICE_CLIENT_MINECRAFT)
                && self.calls.get(channel_id).is_none()
            {
                self.send_voice_state_update(false);
                self.voice_states.remove(&self_id);
            }
            return;
        }
        if let Some(own_state) = own_state.as_ref()
            && own_state.client.as_deref() == Some(VOICE_CLIENT_MINECRAFT)
            && own_state.channel_id.is_some()
        {
            self.push_voice_effect(VoiceEffect::Teardown);
            self.push_voice_effect(VoiceEffect::StopKeepAlive);
            self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
            self.voice.yield_to_minecraft();
            return;
        }
        if let Some(target) = self.voice.target.clone()
            && target.space_id.is_none()
            && self.calls.get(&target.channel_id).is_none()
        {
            self.on_voice_remote_call_ended(&target.channel_id);
            return;
        }
        if self.voice.status == VoiceConnectionStatus::Connected {
            self.push_voice_effect(VoiceEffect::StartKeepAlive);
            self.send_voice_state_update(false);
            return;
        }
        self.reconnect_voice();
    }
}

#[cfg(test)]
mod tests;
