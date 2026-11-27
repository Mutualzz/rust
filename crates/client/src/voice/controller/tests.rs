use serde_json::json;

use super::*;
use crate::GatewayEvent;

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
                "channels": [],
            }),
        ))
        .expect("ready");
    state.take_voice_effects();
    state
}

fn target() -> VoiceTarget {
    VoiceTarget {
        space_id: Some("50".to_owned()),
        channel_id: "60".to_owned(),
    }
}

fn server_update(state: &mut ClientState, endpoint: &str) {
    state
        .apply(dispatch(
            "VOICE_SERVER_UPDATE",
            json!({
                "roomId": "room",
                "spaceId": "50",
                "channelId": "60",
                "voiceEndpoint": endpoint,
                "voiceToken": "voice-token",
                "sessionId": "voice-session",
            }),
        ))
        .expect("server update");
}

fn own_voice_state(state: &mut ClientState, channel_id: Value, client: &str) {
    state
        .apply(dispatch(
            "VOICE_STATE_UPDATE",
            json!({
                "userId": "1",
                "spaceId": "50",
                "channelId": channel_id,
                "selfMute": false,
                "selfDeaf": false,
                "spaceMute": false,
                "spaceDeaf": false,
                "sessionId": "voice-session",
                "client": client,
            }),
        ))
        .expect("voice state");
}

fn connect_generation(effects: &[VoiceEffect]) -> u64 {
    effects
        .iter()
        .find_map(|effect| match effect {
            VoiceEffect::Connect { generation, .. } => Some(*generation),
            _ => None,
        })
        .expect("connect effect")
}

fn connected_state() -> (ClientState, u64) {
    let mut state = ready_state(json!({}));
    state.voice_join(target());
    server_update(&mut state, "ws://voice");
    let generation = connect_generation(&state.take_voice_effects());
    assert!(state.voice_connected(generation));
    state.take_voice_effects();
    (state, generation)
}

#[test]
fn joining_applies_preferences_and_asks_the_gateway_for_a_voice_server() {
    let mut state = ready_state(json!({ "preferredSelfDeaf": true }));
    state.voice_join(target());
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::ApplyMute {
                self_mute: true,
                self_deaf: true,
                space_mute: false,
                mic_test: false,
            },
            VoiceEffect::StartJoinTimeout,
            VoiceEffect::SendStateUpdate(json!({
                "spaceId": "50",
                "channelId": "60",
                "selfMute": true,
                "selfDeaf": true,
                "client": "desktop",
                "refreshRtc": true,
            })),
        ]
    );
    state.voice_join(target());
    assert!(state.take_voice_effects().is_empty());
}

#[test]
fn server_update_connects_and_only_the_latest_generation_counts() {
    let mut state = ready_state(json!({}));
    state.voice_join(target());
    state.take_voice_effects();
    server_update(&mut state, "ws://voice");
    let effects = state.take_voice_effects();
    assert_eq!(effects[0], VoiceEffect::StartJoinTimeout);
    assert_eq!(effects[1], VoiceEffect::Teardown);
    let generation = connect_generation(&effects);
    assert!(matches!(
        &effects[2],
        VoiceEffect::Connect { credentials, .. }
            if credentials.endpoint == "ws://voice" && credentials.token == "voice-token"
    ));
    assert!(!state.voice_connected(generation + 1));
    assert!(state.voice_connected(generation));
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::ClearJoinTimeout,
            VoiceEffect::StartKeepAlive,
            VoiceEffect::StartMic { generation },
        ]
    );
    assert_eq!(state.voice.status, VoiceConnectionStatus::Connected);
    assert_eq!(state.voice.session_id.as_deref(), Some("voice-session"));
}

#[test]
fn a_blank_endpoint_fails_the_join_and_tells_the_server() {
    let mut state = ready_state(json!({}));
    state.voice_join(target());
    state.take_voice_effects();
    server_update(&mut state, " ");
    let effects = state.take_voice_effects();
    assert_eq!(state.voice.status, VoiceConnectionStatus::Failed);
    assert!(state.voice.target.is_none());
    assert!(matches!(
        effects.last(),
        Some(VoiceEffect::SendStateUpdate(payload))
            if payload["spaceId"] == json!("50") && payload["channelId"].is_null()
    ));
}

#[test]
fn timeouts_and_own_state_removal_fail_only_while_connecting() {
    let mut state = ready_state(json!({}));
    state.voice_join(target());
    state.take_voice_effects();
    own_voice_state(&mut state, Value::Null, "desktop");
    assert_eq!(state.voice.status, VoiceConnectionStatus::Failed);
    assert!(
        !state
            .take_voice_effects()
            .iter()
            .any(|effect| matches!(effect, VoiceEffect::SendStateUpdate(_)))
    );

    let (mut connected, _generation) = connected_state();
    connected.voice_join_timed_out();
    assert_eq!(connected.voice.status, VoiceConnectionStatus::Connected);
    assert!(connected.take_voice_effects().is_empty());
}

#[test]
fn a_dropped_voice_socket_reconnects_with_the_same_credentials() {
    let (mut state, generation) = connected_state();
    state.voice_socket_closed(Some(1006), String::new());
    let effects = state.take_voice_effects();
    assert_eq!(state.voice.status, VoiceConnectionStatus::Connecting);
    assert!(state.voice.disconnect_banner.is_none());
    assert!(connect_generation(&effects) > generation);
}

#[test]
fn a_superseded_voice_socket_shows_the_banner_and_stays_out() {
    let (mut state, _generation) = connected_state();
    state.voice_socket_closed(Some(4000), "superseded".to_owned());
    assert_eq!(state.voice.status, VoiceConnectionStatus::Idle);
    assert!(state.voice.target.is_none());
    assert_eq!(state.voice.disconnected_from, Some(target()));
    assert!(state.voice.disconnect_banner.is_some());
    assert!(
        !state
            .take_voice_effects()
            .iter()
            .any(|effect| matches!(effect, VoiceEffect::Connect { .. }))
    );
}

#[test]
fn leaving_tears_down_and_clears_the_server_state() {
    let (mut state, _generation) = connected_state();
    state.voice_leave();
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::ClearJoinTimeout,
            VoiceEffect::Teardown,
            VoiceEffect::StopKeepAlive,
            VoiceEffect::PlaySound(VoiceSound::CallDisconnect),
            VoiceEffect::SendStateUpdate(json!({
                "spaceId": null,
                "channelId": null,
                "selfMute": false,
                "selfDeaf": false,
                "client": "desktop",
            })),
        ]
    );
    assert_eq!(state.voice.status, VoiceConnectionStatus::Idle);
}

#[test]
fn minecraft_taking_the_slot_drops_the_app_session() {
    let (mut state, _generation) = connected_state();
    own_voice_state(&mut state, json!("60"), "minecraft");
    let effects = state.take_voice_effects();
    assert!(effects.contains(&VoiceEffect::Teardown));
    assert!(state.voice.target.is_none());
    assert_eq!(state.voice.status, VoiceConnectionStatus::Idle);
}

#[test]
fn deafening_mutes_saves_preferences_and_unmuting_undeafens() {
    let (mut state, _generation) = connected_state();
    state.voice_toggle_deafen();
    let effects = state.take_voice_effects();
    assert!(state.voice.self_deaf && state.voice.self_mute);
    assert!(effects.contains(&VoiceEffect::SaveSettings(
        json!({ "preferredSelfMute": true, "preferredSelfDeaf": true })
    )));
    assert!(effects.contains(&VoiceEffect::PlaySound(VoiceSound::DeafenOn)));
    assert!(effects.contains(&VoiceEffect::ApplyMute {
        self_mute: true,
        self_deaf: true,
        space_mute: false,
        mic_test: false,
    }));

    state.voice_toggle_mute();
    let effects = state.take_voice_effects();
    assert!(!state.voice.self_deaf && !state.voice.self_mute);
    assert!(effects.contains(&VoiceEffect::PlaySound(VoiceSound::DeafenOff)));
    assert!(matches!(
        effects.iter().find(|effect| matches!(effect, VoiceEffect::SendStateUpdate(_))),
        Some(VoiceEffect::SendStateUpdate(payload)) if payload["selfMute"] == json!(false)
    ));
}

#[test]
fn space_muted_toggles_show_the_moderation_notice() {
    let (mut state, _generation) = connected_state();
    state.voice.space_mute = true;
    state.voice_toggle_mute();
    assert_eq!(
        state.take_voice_effects(),
        vec![VoiceEffect::ShowSpaceModerated(SpaceModeration::Muted)]
    );
    assert!(!state.voice.self_mute);
}

#[test]
fn levels_drive_speaking_and_a_muted_self_never_speaks() {
    let (mut state, _generation) = connected_state();
    let loud = |user_id: &str| (user_id.to_owned(), 0.3_f32);
    let quiet = |user_id: &str| (user_id.to_owned(), 0.0_f32);
    assert!(!state.voice_apply_levels(&[quiet("7"), quiet("1")], 0));
    assert!(state.voice_apply_levels(&[loud("7"), loud("1")], 100));
    assert!(state.voice.is_user_speaking("7"));
    assert!(state.voice.is_user_speaking("1"));

    state.voice_set_mute(true);
    assert!(state.voice_apply_levels(&[loud("7"), loud("1")], 175));
    assert!(!state.voice.is_user_speaking("1"));

    assert!(state.voice_apply_levels(&[], 250));
    assert!(!state.voice.is_user_speaking("7"));

    state.voice_apply_levels(&[quiet("7")], 300);
    state.voice_apply_levels(&[loud("7")], 400);
    assert!(state.voice.is_user_speaking("7"));
    state.voice_leave();
    assert!(state.voice.speaking_users.is_empty());
}

fn remote_voice_state(state: &mut ClientState, user_id: &str, channel_id: Value) {
    state
        .apply(dispatch(
            "VOICE_STATE_UPDATE",
            json!({
                "userId": user_id,
                "spaceId": "50",
                "channelId": channel_id,
                "sessionId": format!("session-{user_id}"),
            }),
        ))
        .expect("remote voice state");
}

#[test]
fn others_joining_and_leaving_my_channel_play_sounds_only_while_connected() {
    let mut state = ready_state(json!({}));
    remote_voice_state(&mut state, "2", json!("60"));
    assert!(state.take_voice_effects().is_empty());

    let (mut state, _generation) = connected_state();
    remote_voice_state(&mut state, "2", json!("60"));
    assert_eq!(
        state.take_voice_effects(),
        vec![VoiceEffect::PlaySound(VoiceSound::UserJoin)]
    );
    remote_voice_state(&mut state, "3", json!("61"));
    assert!(state.take_voice_effects().is_empty());
    remote_voice_state(&mut state, "2", json!("61"));
    assert_eq!(
        state.take_voice_effects(),
        vec![VoiceEffect::PlaySound(VoiceSound::UserLeave)]
    );
    remote_voice_state(&mut state, "3", json!("60"));
    remote_voice_state(&mut state, "3", json!(null));
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::PlaySound(VoiceSound::UserJoin),
            VoiceEffect::PlaySound(VoiceSound::UserLeave),
        ]
    );
    own_voice_state(&mut state, json!("60"), "app");
    assert!(
        !state
            .take_voice_effects()
            .contains(&VoiceEffect::PlaySound(VoiceSound::UserJoin))
    );
}

#[test]
fn push_to_talk_opens_the_mic_only_while_held() {
    let (mut state, _generation) = connected_state();
    assert!(!state.voice_push_to_talk_down());
    assert!(state.take_voice_effects().is_empty());

    state.voice.input_mode = VoiceInputMode::PushToTalk;
    let loud = |user_id: &str| (user_id.to_owned(), 0.3_f32);
    state.voice_apply_levels(&[loud("1")], 0);
    state.voice_apply_levels(&[loud("1")], 100);
    assert!(!state.voice.is_user_speaking("1"));

    assert!(state.voice_push_to_talk_down());
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::SetPushToTalkPressed(true),
            VoiceEffect::PlaySound(VoiceSound::PttStart),
        ]
    );
    state.voice_apply_levels(&[loud("1")], 200);
    state.voice_apply_levels(&[loud("1")], 300);
    assert!(state.voice.is_user_speaking("1"));

    state.voice_push_to_talk_up();
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::SetPushToTalkPressed(false),
            VoiceEffect::PlaySound(VoiceSound::PttStop),
        ]
    );
    state.voice_push_to_talk_up();
    assert_eq!(
        state.take_voice_effects(),
        vec![
            VoiceEffect::SetPushToTalkPressed(false),
            VoiceEffect::PlaySound(VoiceSound::PttStop),
        ]
    );

    state.voice_push_to_talk_down();
    state.take_voice_effects();
    state.voice_push_to_talk_blur();
    assert_eq!(
        state.take_voice_effects(),
        vec![VoiceEffect::SetPushToTalkPressed(false)]
    );

    state.voice_push_to_talk_down();
    state.voice_leave();
    assert!(!state.voice.push_to_talk_active);
    state.take_voice_effects();
    assert!(!state.voice_push_to_talk_down());
}

#[test]
fn mic_test_isolation_mutes_and_deafens_then_restores() {
    let (mut state, _generation) = connected_state();
    state.voice_set_mute(true);
    state.voice_set_deaf(false);
    state.take_voice_effects();

    state.voice_begin_mic_test_isolation();
    assert!(state.voice.self_mute && state.voice.self_deaf);
    let effects = state.take_voice_effects();
    assert!(effects.contains(&VoiceEffect::ApplyMute {
        self_mute: true,
        self_deaf: true,
        space_mute: false,
        mic_test: true,
    }));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, VoiceEffect::PlaySound(_)))
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, VoiceEffect::SaveSettings(_)))
    );

    state.voice_end_mic_test_isolation();
    assert!(state.voice.self_mute);
    assert!(!state.voice.self_deaf);
    assert!(
        state
            .take_voice_effects()
            .contains(&VoiceEffect::ApplyMute {
                self_mute: true,
                self_deaf: false,
                space_mute: false,
                mic_test: false,
            })
    );
    state.voice_end_mic_test_isolation();
    assert!(state.take_voice_effects().is_empty());
}
