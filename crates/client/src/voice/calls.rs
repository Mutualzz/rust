use std::collections::{HashMap, HashSet};

use mutualzz_protocol::{ApiCall, CallStatus};

pub const CALL_DELETE_REASON_LEFT_CHANNEL: &str = "left_channel";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallEffect {
    RemoteCallEnded {
        channel_id: String,
    },
    RemoveVoiceState {
        user_id: String,
        channel_id: Option<String>,
    },
    RemoveChannelVoiceStates {
        channel_id: String,
    },
    SendCancel {
        call_id: String,
    },
    ResolveChannel {
        channel_id: String,
    },
    Request(Box<super::CallRequest>),
}

#[derive(Debug, Default)]
pub struct Calls {
    by_channel: HashMap<String, ApiCall>,
    dismissed: HashMap<String, String>,
    pending_cancel: HashSet<String>,
}

fn normalized(mut call: ApiCall) -> ApiCall {
    call.reason = None;
    call
}

impl Calls {
    pub fn get(&self, channel_id: &str) -> Option<&ApiCall> {
        self.by_channel.get(channel_id)
    }

    pub fn all(&self) -> impl Iterator<Item = &ApiCall> {
        self.by_channel.values()
    }

    pub fn is_active(&self, channel_id: &str) -> bool {
        self.get(channel_id)
            .is_some_and(|call| call.status != CallStatus::Ended)
    }

    pub fn is_ringing_for_me(&self, channel_id: &str, self_id: &str) -> bool {
        self.get(channel_id)
            .is_some_and(|call| call.ringing.iter().any(|id| id == self_id))
    }

    pub fn is_outgoing(&self, channel_id: &str, self_id: &str) -> bool {
        self.get(channel_id).is_some_and(|call| {
            call.status == CallStatus::Ringing
                && call.initiator_id == self_id
                && !call.ringing.is_empty()
        })
    }

    pub fn incoming_ringing_channel_id(&self, self_id: &str, do_not_disturb: bool) -> Option<&str> {
        if do_not_disturb {
            return None;
        }
        self.by_channel
            .values()
            .filter(|call| call.status != CallStatus::Ended)
            .find(|call| call.ringing.iter().any(|id| id == self_id))
            .map(|call| call.channel_id.as_str())
    }

    pub fn outgoing_ringing_channel_id(&self, self_id: &str) -> Option<&str> {
        self.by_channel
            .keys()
            .find(|channel_id| self.is_outgoing(channel_id, self_id))
            .map(String::as_str)
    }

    pub(crate) fn dismiss(&mut self, call: &ApiCall) {
        self.dismissed
            .insert(call.channel_id.clone(), call.id.clone());
    }

    pub(crate) fn clear_dismissed(&mut self, channel_id: &str) {
        self.dismissed.remove(channel_id);
    }

    pub(crate) fn clear_pending_cancel(&mut self, channel_id: &str) {
        self.pending_cancel.remove(channel_id);
    }

    pub(crate) fn set(&mut self, call: ApiCall) {
        self.by_channel.insert(call.channel_id.clone(), call);
    }

    pub(crate) fn remove(&mut self, channel_id: &str) -> Option<ApiCall> {
        self.by_channel.remove(channel_id)
    }

    pub fn mark_pending_cancel(&mut self, channel_id: &str) {
        self.pending_cancel.insert(channel_id.to_owned());
    }

    fn is_dismissed(&self, call: &ApiCall) -> bool {
        if self.pending_cancel.contains(&call.channel_id) {
            return true;
        }
        self.dismissed.get(&call.channel_id) == Some(&call.id)
    }

    fn take_pending_cancel(
        &mut self,
        call: &ApiCall,
        self_id: Option<&str>,
    ) -> Option<Vec<CallEffect>> {
        if !self.pending_cancel.contains(&call.channel_id) {
            return None;
        }
        if self_id == Some(call.initiator_id.as_str()) {
            self.pending_cancel.remove(&call.channel_id);
            self.dismiss(call);
            return Some(vec![CallEffect::SendCancel {
                call_id: call.id.clone(),
            }]);
        }
        self.pending_cancel.remove(&call.channel_id);
        None
    }

    pub fn hydrate(&mut self, calls: Vec<ApiCall>) -> Vec<CallEffect> {
        let mut previous: HashSet<String> = self.by_channel.keys().cloned().collect();
        self.clear();
        for call in calls {
            if call.status == CallStatus::Ended {
                continue;
            }
            previous.remove(&call.channel_id);
            self.by_channel
                .insert(call.channel_id.clone(), normalized(call));
        }
        let mut ended: Vec<String> = previous.into_iter().collect();
        ended.sort();
        ended
            .into_iter()
            .map(|channel_id| CallEffect::RemoteCallEnded { channel_id })
            .collect()
    }

    pub fn on_call_create(&mut self, call: ApiCall, self_id: Option<&str>) -> Vec<CallEffect> {
        if call.status == CallStatus::Ended {
            return Vec::new();
        }
        if let Some(effects) = self.take_pending_cancel(&call, self_id) {
            return effects;
        }
        if self.is_dismissed(&call) {
            return Vec::new();
        }
        self.dismissed.remove(&call.channel_id);
        self.by_channel
            .insert(call.channel_id.clone(), normalized(call));
        Vec::new()
    }

    pub fn on_call_update(
        &mut self,
        call: ApiCall,
        self_id: Option<&str>,
        joining_channel_id: Option<&str>,
    ) -> Vec<CallEffect> {
        if call.status == CallStatus::Ended {
            return self.on_call_delete(call, self_id);
        }
        if let Some(effects) = self.take_pending_cancel(&call, self_id) {
            return effects;
        }
        if self.is_dismissed(&call) {
            return Vec::new();
        }
        let channel_id = call.channel_id.clone();
        let previous = self.by_channel.insert(channel_id.clone(), normalized(call));
        let (Some(self_id), Some(previous)) = (self_id, previous) else {
            return Vec::new();
        };
        let includes_self = |call: &ApiCall| {
            call.accepted.iter().any(|id| id == self_id)
                || call.ringing.iter().any(|id| id == self_id)
        };
        let still_in = self.by_channel.get(&channel_id).is_some_and(includes_self);
        if !includes_self(&previous) || still_in || joining_channel_id == Some(channel_id.as_str())
        {
            return Vec::new();
        }
        vec![
            CallEffect::RemoveVoiceState {
                user_id: self_id.to_owned(),
                channel_id: Some(channel_id.clone()),
            },
            CallEffect::RemoteCallEnded { channel_id },
        ]
    }

    pub fn on_call_delete(&mut self, call: ApiCall, self_id: Option<&str>) -> Vec<CallEffect> {
        let channel_id = call.channel_id.clone();
        if call.reason.as_deref() == Some(CALL_DELETE_REASON_LEFT_CHANNEL) {
            let mut effects = Vec::new();
            if let Some(self_id) = self_id {
                if let Some(existing) = self
                    .by_channel
                    .get_mut(&channel_id)
                    .filter(|existing| existing.status != CallStatus::Ended)
                {
                    existing.ringing.retain(|id| id != self_id);
                    existing.accepted.retain(|id| id != self_id);
                }
                effects.push(CallEffect::RemoveVoiceState {
                    user_id: self_id.to_owned(),
                    channel_id: None,
                });
            }
            effects.push(CallEffect::RemoteCallEnded { channel_id });
            return effects;
        }
        self.dismissed.remove(&channel_id);
        self.pending_cancel.remove(&channel_id);
        self.by_channel.remove(&channel_id);
        vec![
            CallEffect::RemoveChannelVoiceStates {
                channel_id: channel_id.clone(),
            },
            CallEffect::RemoteCallEnded { channel_id },
        ]
    }

    pub fn clear(&mut self) {
        self.dismissed.clear();
        self.pending_cancel.clear();
        self.by_channel.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(channel_id: &str, status: CallStatus, ringing: &[&str], accepted: &[&str]) -> ApiCall {
        ApiCall {
            id: format!("call-{channel_id}"),
            channel_id: channel_id.to_owned(),
            initiator_id: "caller".to_owned(),
            status,
            silent: false,
            ringing: ringing.iter().map(|id| (*id).to_owned()).collect(),
            accepted: accepted.iter().map(|id| (*id).to_owned()).collect(),
            created_at: 100,
            alone_since: None,
            solo_timeout_ms: 180_000,
            connected: None,
            reason: None,
        }
    }

    #[test]
    fn hydrate_skips_ended_calls_and_reports_vanished_ones() {
        let mut calls = Calls::default();
        calls.on_call_create(
            call("dm-a", CallStatus::Ringing, &["me"], &["caller"]),
            Some("me"),
        );
        let effects = calls.hydrate(vec![
            call("dm-b", CallStatus::Active, &[], &["caller"]),
            call("dm-c", CallStatus::Ended, &[], &[]),
        ]);
        assert_eq!(
            effects,
            vec![CallEffect::RemoteCallEnded {
                channel_id: "dm-a".to_owned()
            }]
        );
        assert!(calls.is_active("dm-b"));
        assert!(calls.get("dm-c").is_none());
    }

    #[test]
    fn incoming_ringing_respects_do_not_disturb() {
        let mut calls = Calls::default();
        calls.on_call_create(
            call("dm", CallStatus::Ringing, &["me"], &["caller"]),
            Some("me"),
        );
        assert_eq!(calls.incoming_ringing_channel_id("me", false), Some("dm"));
        assert_eq!(calls.incoming_ringing_channel_id("me", true), None);
        assert!(calls.is_ringing_for_me("dm", "me"));
        assert_eq!(calls.outgoing_ringing_channel_id("caller"), Some("dm"));
        assert!(calls.is_outgoing("dm", "caller"));
    }

    #[test]
    fn update_that_drops_self_ends_the_call_locally() {
        let mut calls = Calls::default();
        calls.on_call_create(
            call("dm", CallStatus::Active, &[], &["caller", "me"]),
            Some("me"),
        );
        let effects = calls.on_call_update(
            call("dm", CallStatus::Active, &[], &["caller"]),
            Some("me"),
            None,
        );
        assert_eq!(
            effects,
            vec![
                CallEffect::RemoveVoiceState {
                    user_id: "me".to_owned(),
                    channel_id: Some("dm".to_owned()),
                },
                CallEffect::RemoteCallEnded {
                    channel_id: "dm".to_owned()
                },
            ]
        );
        calls.on_call_create(
            call("dm", CallStatus::Active, &[], &["caller", "me"]),
            Some("me"),
        );
        let joining = calls.on_call_update(
            call("dm", CallStatus::Active, &[], &["caller"]),
            Some("me"),
            Some("dm"),
        );
        assert!(joining.is_empty());
    }

    #[test]
    fn personal_leave_keeps_the_call_for_others() {
        let mut calls = Calls::default();
        calls.on_call_create(
            call("dm", CallStatus::Active, &[], &["caller", "me"]),
            Some("me"),
        );
        let mut leave = call("dm", CallStatus::Active, &[], &[]);
        leave.reason = Some(CALL_DELETE_REASON_LEFT_CHANNEL.to_owned());
        calls.on_call_delete(leave, Some("me"));
        assert_eq!(
            calls.get("dm").map(|call| call.accepted.clone()),
            Some(vec!["caller".to_owned()])
        );
        let effects = calls.on_call_delete(call("dm", CallStatus::Ended, &[], &[]), Some("me"));
        assert!(calls.get("dm").is_none());
        assert_eq!(
            effects[0],
            CallEffect::RemoveChannelVoiceStates {
                channel_id: "dm".to_owned()
            }
        );
    }

    #[test]
    fn an_active_call_that_still_rings_someone_is_not_outgoing() {
        let mut calls = Calls::default();
        calls.on_call_create(
            call("dm", CallStatus::Active, &["friend"], &["caller"]),
            Some("caller"),
        );
        assert!(!calls.is_outgoing("dm", "caller"));
        assert_eq!(calls.outgoing_ringing_channel_id("caller"), None);
    }

    #[test]
    fn pending_cancel_sends_cancel_for_own_call_and_dismisses_only_that_call() {
        let mut calls = Calls::default();
        calls.mark_pending_cancel("dm");
        let effects = calls.on_call_create(
            call("dm", CallStatus::Ringing, &["friend"], &["caller"]),
            Some("caller"),
        );
        assert_eq!(
            effects,
            vec![CallEffect::SendCancel {
                call_id: "call-dm".to_owned()
            }]
        );
        assert!(calls.get("dm").is_none());
        calls.on_call_create(
            call("dm", CallStatus::Ringing, &["friend"], &["caller"]),
            Some("caller"),
        );
        assert!(calls.get("dm").is_none());
        let mut next = call("dm", CallStatus::Ringing, &["friend"], &["caller"]);
        next.id = "call-next".to_owned();
        calls.on_call_create(next, Some("caller"));
        assert!(calls.is_active("dm"));
    }
}
