use serde_json::json;

use super::*;
use crate::GatewayEvent;

const DM: &str = "90";

fn dispatch(name: &str, data: Value) -> GatewayEvent {
    GatewayEvent::Dispatch {
        name: name.to_owned(),
        sequence: None,
        data,
    }
}

fn ready_state(settings: Value) -> ClientState {
    let mut state = ClientState::default();
    state
        .apply(dispatch(
            "READY",
            json!({
                "sessionId": "session",
                "user": { "id": "1", "username": "me" },
                "settings": settings,
                "spaces": [],
                "channels": [{
                    "id": DM,
                    "type": 3,
                    "position": 0,
                    "recipients": [
                        { "id": "1", "username": "me" },
                        { "id": "2", "username": "friend" }
                    ]
                }],
            }),
        ))
        .expect("ready");
    state.take_voice_effects();
    state.take_call_effects();
    state
}

fn requests(state: &mut ClientState) -> Vec<CallRequest> {
    state
        .take_call_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            CallEffect::Request(request) => Some(*request),
            _ => None,
        })
        .collect()
}

fn incoming_call() -> ApiCall {
    ApiCall {
        id: "700".to_owned(),
        channel_id: DM.to_owned(),
        initiator_id: "2".to_owned(),
        status: CallStatus::Ringing,
        silent: false,
        ringing: vec!["1".to_owned()],
        accepted: vec!["2".to_owned()],
        created_at: 10,
        alone_since: None,
        solo_timeout_ms: CALL_SOLO_TIMEOUT_MS,
        connected: None,
        reason: None,
    }
}

#[test]
fn starting_a_call_rings_the_other_recipient_and_primes_the_join() {
    let mut state = ready_state(json!({ "preferredSelfDeaf": true }));
    state.call_start(DM, false, 100);

    let call = state.calls.get(DM).expect("optimistic call");
    assert_eq!(call.id, "pending:90");
    assert_eq!(call.status, CallStatus::Ringing);
    assert_eq!(call.ringing, ["2"]);
    assert_eq!(call.accepted, ["1"]);
    assert_eq!(call.solo_timeout_ms, 180_000);
    assert_eq!(state.voice.current_channel_id(), Some(DM));
    assert!(state.voice.self_mute && state.voice.self_deaf);
    assert!(
        state
            .take_voice_effects()
            .contains(&VoiceEffect::StartJoinTimeout)
    );

    let sent = requests(&mut state);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].opcode, Opcode::CallCreate);
    assert_eq!(
        sent[0].fields,
        json!({ "channelId": DM, "silent": false, "selfMute": true, "selfDeaf": true })
    );

    state.call_recover(sent[0].on_error.clone());
    assert!(state.calls.get(DM).is_none());
}

#[test]
fn silent_calls_start_active_without_ringing() {
    let mut state = ready_state(json!({}));
    state.call_start(DM, true, 100);
    let call = state.calls.get(DM).expect("call");
    assert_eq!(call.status, CallStatus::Active);
    assert!(call.ringing.is_empty());
}

#[test]
fn accepting_moves_me_to_accepted_and_rolls_back_on_error() {
    let mut state = ready_state(json!({}));
    state.calls.set(incoming_call());
    state.call_accept(DM);

    let call = state.calls.get(DM).expect("call");
    assert_eq!(call.status, CallStatus::Active);
    assert!(call.ringing.is_empty());
    assert_eq!(call.accepted, ["2", "1"]);
    let sent = requests(&mut state);
    assert_eq!(sent[0].fields["action"], "accept");
    assert_eq!(sent[0].fields["callId"], "700");

    state.call_recover(sent[0].on_error.clone());
    assert_eq!(state.calls.get(DM), Some(&incoming_call()));
}

#[test]
fn declining_an_incoming_call_dismisses_it_and_plays_the_decline_sound() {
    let mut state = ready_state(json!({}));
    state.calls.set(incoming_call());
    state.call_decline(DM);

    assert!(state.calls.get(DM).is_none());
    assert!(
        state
            .take_voice_effects()
            .contains(&VoiceEffect::PlaySound(VoiceSound::CallDecline))
    );
    let sent = requests(&mut state);
    assert_eq!(sent[0].fields["action"], "decline");
    assert_eq!(
        sent[0].on_error,
        CallRecovery::Restore {
            channel_id: DM.to_owned(),
            call: Some(incoming_call()),
            clear_dismissed: true,
            clear_pending_cancel: false,
        }
    );
}

#[test]
fn cancelling_before_the_server_answers_keeps_the_pending_cancel() {
    let mut state = ready_state(json!({}));
    state.call_start(DM, false, 100);
    requests(&mut state);
    state.call_cancel(DM);

    assert!(state.calls.get(DM).is_none());
    let sent = requests(&mut state);
    assert_eq!(
        sent[0].fields,
        json!({ "callId": "pending:90", "action": "cancel" })
    );
    assert_eq!(sent[0].on_success, CallRecovery::Nothing);

    let mut own = incoming_call();
    own.initiator_id = "1".to_owned();
    state.calls.clear_pending_cancel(DM);
    state.calls.set(own);
    state.call_cancel(DM);
    assert_eq!(
        requests(&mut state)[0].on_success,
        CallRecovery::ClearPendingCancel {
            channel_id: DM.to_owned()
        }
    );
}

#[test]
fn leaving_a_dm_call_alone_cancels_it_once() {
    let mut state = ready_state(json!({}));
    state.call_start(DM, false, 100);
    requests(&mut state);

    state.voice_leave();
    let sent = requests(&mut state);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].fields["action"], "cancel");
    assert!(state.voice.target.is_none());
}

#[test]
fn a_failed_accept_puts_me_back_in_ringing() {
    let mut state = ready_state(json!({}));
    state.calls.set(incoming_call());
    state.call_accept(DM);
    requests(&mut state);
    state.call_revert_optimistic_join(DM);
    let call = state.calls.get(DM).expect("call");
    assert_eq!(call.status, CallStatus::Ringing);
    assert_eq!(call.ringing, ["1"]);
    assert_eq!(call.accepted, ["2"]);
}

#[test]
fn declining_a_group_call_keeps_it_joinable() {
    let mut state = ready_state(json!({}));
    if let Some(channel) = state.channels.get_mut(DM) {
        channel.channel_type = ChannelType::GroupDm;
    }
    state.calls.set(incoming_call());
    state.call_decline(DM);
    let call = state.calls.get(DM).expect("call");
    assert!(call.ringing.is_empty());
    assert_eq!(call.accepted, ["2"]);
}

#[test]
fn being_dropped_from_a_call_keeps_my_voice_state_elsewhere() {
    let mut state = ready_state(json!({}));
    state.calls.set(incoming_call());
    state.voice_states.upsert(
        serde_json::from_value(json!({
            "userId": "1", "spaceId": "5", "channelId": "6", "sessionId": "session",
        }))
        .expect("voice state"),
    );
    let mut dropped = incoming_call();
    dropped.ringing.clear();
    state
        .apply(dispatch(
            "CALL_UPDATE",
            serde_json::to_value(dropped).expect("call"),
        ))
        .expect("update");
    assert!(state.voice_states.get("1").is_some());
}
