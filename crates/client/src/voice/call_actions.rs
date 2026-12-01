use mutualzz_protocol::{ApiCall, CallStatus, ChannelType, Opcode};
use serde_json::{Value, json};

use super::{CallEffect, VoiceEffect, VoiceSound, VoiceTarget};
use crate::ClientState;

pub const CALL_SOLO_TIMEOUT_MS: i64 = 180_000;
const PENDING_CALL_ID_PREFIX: &str = "pending:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallRecovery {
    Nothing,
    Restore {
        channel_id: String,
        call: Option<ApiCall>,
        clear_dismissed: bool,
        clear_pending_cancel: bool,
    },
    RevertOptimisticJoin {
        channel_id: String,
    },
    ClearPendingCancel {
        channel_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRequest {
    pub opcode: Opcode,
    pub fields: Value,
    pub on_success: CallRecovery,
    pub on_error: CallRecovery,
}

fn respond(call_id: &str, action: &str) -> Value {
    json!({ "callId": call_id, "action": action })
}

fn without(ids: &[String], user_id: &str) -> Vec<String> {
    ids.iter().filter(|id| *id != user_id).cloned().collect()
}

impl ClientState {
    fn preferred_mute_fields(&self, fields: &mut Value) {
        let preferences = self.voice_preferences;
        if let Some(object) = fields.as_object_mut() {
            object.insert(
                "selfMute".to_owned(),
                Value::Bool(preferences.self_mute || preferences.self_deaf),
            );
            object.insert("selfDeaf".to_owned(), Value::Bool(preferences.self_deaf));
        }
    }

    fn push_call_request(&mut self, request: CallRequest) {
        self.pending_call_effects
            .push(CallEffect::Request(Box::new(request)));
    }

    fn recipient_ids_for_channel(&self, channel_id: &str) -> Vec<String> {
        self.channels
            .get(channel_id)
            .and_then(|channel| channel.recipients.as_ref())
            .map(|recipients| recipients.iter().map(|user| user.id.clone()).collect())
            .unwrap_or_default()
    }

    fn others_in_voice(&self, channel_id: &str, self_id: Option<&str>) -> usize {
        self.voice_states
            .by_channel(channel_id)
            .into_iter()
            .filter(|state| self_id != Some(state.user_id.as_str()))
            .count()
    }

    pub fn voice_prime_join(&mut self, target: VoiceTarget) {
        let preferences = self.voice_preferences;
        let teardown_previous = self.voice.prime_join(target, preferences);
        if teardown_previous {
            self.push_voice_effect(VoiceEffect::ClearJoinTimeout);
            self.abort_and_teardown();
            self.push_voice_effect(VoiceEffect::StopKeepAlive);
            self.voice.clear_speaking();
            self.voice.push_to_talk_active = false;
            self.voice.camera_enabled = false;
            self.voice.clear_screen_share();
        }
        self.voice.disconnect_banner = None;
        self.push_voice_effect(VoiceEffect::StartJoinTimeout);
    }

    pub fn call_start(&mut self, channel_id: &str, silent: bool, now: i64) {
        let self_id = self.own_user_id();
        self.calls.clear_pending_cancel(channel_id);
        self.calls.clear_dismissed(channel_id);
        if let Some(self_id) = self_id.as_deref()
            && self.calls.get(channel_id).is_none()
        {
            let ringing: Vec<String> = if silent {
                Vec::new()
            } else {
                without(&self.recipient_ids_for_channel(channel_id), self_id)
            };
            let status = if silent || ringing.is_empty() {
                CallStatus::Active
            } else {
                CallStatus::Ringing
            };
            self.calls.set(ApiCall {
                id: format!("{PENDING_CALL_ID_PREFIX}{channel_id}"),
                channel_id: channel_id.to_owned(),
                initiator_id: self_id.to_owned(),
                status,
                silent,
                ringing,
                accepted: vec![self_id.to_owned()],
                created_at: now,
                alone_since: Some(now),
                solo_timeout_ms: CALL_SOLO_TIMEOUT_MS,
                connected: Some(false),
                reason: None,
            });
        }
        self.voice_prime_join(VoiceTarget {
            space_id: None,
            channel_id: channel_id.to_owned(),
        });
        let mut fields = json!({ "channelId": channel_id, "silent": silent });
        self.preferred_mute_fields(&mut fields);
        self.push_call_request(CallRequest {
            opcode: Opcode::CallCreate,
            fields,
            on_success: CallRecovery::Nothing,
            on_error: CallRecovery::RevertOptimisticJoin {
                channel_id: channel_id.to_owned(),
            },
        });
    }

    pub fn call_accept(&mut self, channel_id: &str) {
        let Some(call) = self.calls.get(channel_id).cloned() else {
            return;
        };
        self.calls.clear_pending_cancel(channel_id);
        self.calls.clear_dismissed(channel_id);
        if let Some(self_id) = self.own_user_id() {
            let mut current = call.clone();
            current.status = CallStatus::Active;
            current.ringing = without(&current.ringing, &self_id);
            if !current.accepted.contains(&self_id) {
                current.accepted.push(self_id);
            }
            self.calls.set(current);
        }
        self.voice_prime_join(VoiceTarget {
            space_id: None,
            channel_id: channel_id.to_owned(),
        });
        let mut fields = respond(&call.id, "accept");
        self.preferred_mute_fields(&mut fields);
        self.push_call_request(CallRequest {
            opcode: Opcode::CallRespond,
            fields,
            on_success: CallRecovery::Nothing,
            on_error: CallRecovery::Restore {
                channel_id: channel_id.to_owned(),
                call: Some(call),
                clear_dismissed: false,
                clear_pending_cancel: false,
            },
        });
    }

    pub fn call_decline(&mut self, channel_id: &str) {
        let Some(call) = self.calls.get(channel_id).cloned() else {
            return;
        };
        let Some(self_id) = self.own_user_id() else {
            return;
        };
        let is_initiator = call.initiator_id == self_id;
        let in_accepted = call.accepted.contains(&self_id);
        let others_remain = call.accepted.iter().any(|id| *id != self_id)
            || call.ringing.iter().any(|id| *id != self_id);
        let mut trimmed = call.clone();
        trimmed.ringing = without(&call.ringing, &self_id);
        trimmed.accepted = without(&call.accepted, &self_id);
        let is_group = self
            .channels
            .get(channel_id)
            .is_some_and(|channel| channel.channel_type == ChannelType::GroupDm);
        if is_initiator || is_group || (in_accepted && others_remain) {
            self.calls.set(trimmed);
        } else {
            self.calls.dismiss(&call);
            self.calls.remove(channel_id);
        }
        self.push_voice_effect(VoiceEffect::PlaySound(VoiceSound::CallDecline));
        self.push_call_request(CallRequest {
            opcode: Opcode::CallRespond,
            fields: respond(&call.id, "decline"),
            on_success: CallRecovery::Nothing,
            on_error: CallRecovery::Restore {
                channel_id: channel_id.to_owned(),
                call: Some(call),
                clear_dismissed: true,
                clear_pending_cancel: false,
            },
        });
    }

    pub fn call_cancel(&mut self, channel_id: &str) {
        let self_id = self.own_user_id();
        let Some(call) = self.calls.get(channel_id).cloned() else {
            self.calls.mark_pending_cancel(channel_id);
            self.push_call_request(CallRequest {
                opcode: Opcode::CallRespond,
                fields: respond(&format!("{PENDING_CALL_ID_PREFIX}{channel_id}"), "cancel"),
                on_success: CallRecovery::Nothing,
                on_error: CallRecovery::Nothing,
            });
            return;
        };
        let restore = CallRecovery::Restore {
            channel_id: channel_id.to_owned(),
            call: Some(call.clone()),
            clear_dismissed: true,
            clear_pending_cancel: true,
        };
        if self.others_in_voice(channel_id, self_id.as_deref()) > 0 {
            let mut connected = call.clone();
            connected.ringing.clear();
            connected.status = CallStatus::Active;
            connected.connected = Some(true);
            self.calls.set(connected);
            self.push_call_request(CallRequest {
                opcode: Opcode::CallRespond,
                fields: respond(&call.id, "cancel"),
                on_success: CallRecovery::Nothing,
                on_error: restore,
            });
            return;
        }
        self.calls.mark_pending_cancel(channel_id);
        self.calls.dismiss(&call);
        self.calls.remove(channel_id);
        let on_success = if call.id.starts_with(PENDING_CALL_ID_PREFIX) {
            CallRecovery::Nothing
        } else {
            CallRecovery::ClearPendingCancel {
                channel_id: channel_id.to_owned(),
            }
        };
        self.push_call_request(CallRequest {
            opcode: Opcode::CallRespond,
            fields: respond(&call.id, "cancel"),
            on_success,
            on_error: restore,
        });
    }

    pub fn call_end_on_voice_leave(&mut self, channel_id: &str) {
        let self_id = self.own_user_id();
        if self.others_in_voice(channel_id, self_id.as_deref()) > 0 {
            return;
        }
        if let (Some(call), Some(self_id)) = (self.calls.get(channel_id), self_id.as_deref()) {
            if call.initiator_id == self_id {
                self.call_cancel(channel_id);
                return;
            }
            if call.accepted.iter().any(|id| id == self_id)
                || call.ringing.iter().any(|id| id == self_id)
            {
                self.call_abandon(channel_id);
                return;
            }
        }
        self.call_cancel(channel_id);
    }

    pub fn call_end_on_join_fail(&mut self, channel_id: &str) {
        let self_id = self.own_user_id();
        if let (Some(call), Some(self_id)) = (self.calls.get(channel_id), self_id.as_deref()) {
            if call.initiator_id == self_id {
                self.call_cancel(channel_id);
            } else {
                self.call_abandon(channel_id);
            }
            return;
        }
        self.call_cancel(channel_id);
    }

    pub fn call_abandon(&mut self, channel_id: &str) {
        let Some(call) = self.calls.get(channel_id).cloned() else {
            return;
        };
        let Some(self_id) = self.own_user_id() else {
            self.calls.remove(channel_id);
            return;
        };
        let is_initiator = call.initiator_id == self_id;
        let in_ringing = call.ringing.contains(&self_id);
        let in_accepted = call.accepted.contains(&self_id);
        if !is_initiator && !in_ringing && !in_accepted {
            return;
        }
        if is_initiator {
            let other_accepted = without(&call.accepted, &self_id);
            if self.others_in_voice(channel_id, Some(&self_id)) == 0 && other_accepted.is_empty() {
                self.call_cancel(channel_id);
                return;
            }
            let mut current = call.clone();
            current.accepted = other_accepted;
            self.calls.set(current);
            self.push_call_request(CallRequest {
                opcode: Opcode::CallRespond,
                fields: respond(&call.id, "decline"),
                on_success: CallRecovery::Nothing,
                on_error: CallRecovery::Nothing,
            });
            return;
        }
        self.call_decline(channel_id);
    }

    pub fn call_revert_optimistic_join(&mut self, channel_id: &str) {
        let (Some(current), Some(self_id)) =
            (self.calls.get(channel_id).cloned(), self.own_user_id())
        else {
            return;
        };
        if current.initiator_id == self_id {
            let other_accepted = without(&current.accepted, &self_id);
            if other_accepted.is_empty() && self.others_in_voice(channel_id, Some(&self_id)) == 0 {
                self.calls.remove(channel_id);
                return;
            }
            let mut reverted = current;
            reverted.accepted = other_accepted;
            self.calls.set(reverted);
            return;
        }
        let mut reverted = current.clone();
        if !reverted.ringing.contains(&self_id) {
            reverted.ringing.push(self_id.clone());
        }
        reverted.accepted = without(&current.accepted, &self_id);
        if !reverted.ringing.is_empty() {
            reverted.status = CallStatus::Ringing;
        }
        self.calls.set(reverted);
    }

    pub fn call_recover(&mut self, recovery: CallRecovery) {
        match recovery {
            CallRecovery::Nothing => {}
            CallRecovery::Restore {
                channel_id,
                call,
                clear_dismissed,
                clear_pending_cancel,
            } => {
                if let Some(call) = call {
                    self.calls.set(call);
                }
                if clear_dismissed {
                    self.calls.clear_dismissed(&channel_id);
                }
                if clear_pending_cancel {
                    self.calls.clear_pending_cancel(&channel_id);
                }
            }
            CallRecovery::RevertOptimisticJoin { channel_id } => {
                self.call_revert_optimistic_join(&channel_id)
            }
            CallRecovery::ClearPendingCancel { channel_id } => {
                self.calls.clear_pending_cancel(&channel_id)
            }
        }
    }
}

#[cfg(test)]
mod tests;
