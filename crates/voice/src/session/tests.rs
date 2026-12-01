use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;

const ROUTER: &str = include_str!("../mediasoup/fixtures/router_rtp_capabilities.json");
const TRANSPORT: &str = include_str!("../mediasoup/fixtures/transport.json");
const CONSUMERS: &str = include_str!("../mediasoup/fixtures/consumers.json");

fn transport_options(id: &str) -> Value {
    let mut options: Value = serde_json::from_str(TRANSPORT).expect("transport fixture");
    options["id"] = json!(id);
    options
}

fn reply(id: &Value, data: Value) -> Message {
    Message::text(json!({ "id": id, "ok": true, "data": data }).to_string())
}

fn push(op: &str, data: Value) -> Message {
    Message::text(json!({ "op": op, "data": data }).to_string())
}

async fn serve() -> (String, Arc<StdMutex<Vec<(u64, Value)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let received = Arc::new(StdMutex::new(Vec::new()));
    let log = received.clone();
    tokio::spawn(async move {
        let (stream, _peer) = listener.accept().await.expect("accept");
        let mut socket = accept_async(stream).await.expect("handshake");
        let router: Value = serde_json::from_str(ROUTER).expect("router fixture");
        let consumers: Value = serde_json::from_str(CONSUMERS).expect("consumers fixture");
        while let Some(Ok(message)) = socket.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let envelope: Value = serde_json::from_str(text.as_str()).expect("json");
            let id = envelope["id"].clone();
            let opcode = envelope["op"].as_u64().expect("opcode");
            log.lock()
                .expect("log")
                .push((opcode, envelope["data"].clone()));
            let answer = match opcode {
                9 => reply(&id, json!({ "rtpCapabilities": router })),
                2 => {
                    let direction = envelope["data"]["direction"].as_str().unwrap_or_default();
                    reply(
                        &id,
                        json!({ "transportOptions": transport_options(&format!("{direction}-transport")) }),
                    )
                }
                1 => {
                    socket
                        .send(reply(&id, json!({})))
                        .await
                        .expect("set caps reply");
                    push(
                        "VOICE_NEW_PRODUCER",
                        json!({ "producerId": "remote-audio", "userId": "7", "mediaKind": "audio" }),
                    )
                }
                3 | 6 | 7 => reply(&id, json!({})),
                5 => reply(
                    &id,
                    json!({
                        "consumerOptions": {
                            "id": "consumer-1",
                            "producerId": envelope["data"]["producerId"],
                            "kind": "audio",
                            "rtpParameters": consumers["audio"],
                        }
                    }),
                ),
                _ => continue,
            };
            socket.send(answer).await.expect("send");
            if opcode == 6 {
                socket
                    .send(push(
                        "VOICE_PRODUCER_CLOSED",
                        json!({ "producerId": "remote-audio" }),
                    ))
                    .await
                    .expect("closed push");
            }
        }
    });
    (format!("ws://{address}"), received)
}

async fn next_event(events: &mut mpsc::UnboundedReceiver<SessionEvent>) -> SessionEvent {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), events.recv())
            .await
            .expect("event in time")
            .expect("event");
        if !matches!(event, SessionEvent::Levels(_)) {
            return event;
        }
    }
}

#[tokio::test]
async fn session_connects_consumes_a_new_producer_and_tears_down() {
    let (endpoint, received) = serve().await;
    let (event_sender, mut events) = mpsc::unbounded_channel();
    let session = VoiceSession::connect(
        PeerConnectionFactory::default(),
        VoiceSessionOptions {
            endpoint,
            token: "voice-token".to_owned(),
            self_user_id: "1".to_owned(),
            ..VoiceSessionOptions::default()
        },
        event_sender,
    )
    .await
    .expect("connects");

    assert_eq!(
        next_event(&mut events).await,
        SessionEvent::AudioConsumed {
            user_id: "7".to_owned(),
            producer_id: "remote-audio".to_owned(),
            kind: MediaKind::Audio,
        }
    );
    assert_eq!(
        next_event(&mut events).await,
        SessionEvent::ProducerClosed {
            producer_id: "remote-audio".to_owned(),
        }
    );
    assert!(session.inner.state.lock().await.consumers.is_empty());

    {
        let received = received.lock().expect("log");
        let opcodes: Vec<u64> = received.iter().map(|(opcode, _data)| *opcode).collect();
        assert_eq!(opcodes[0], 9);
        assert_eq!(received[0].1, json!({ "token": "voice-token" }));
        assert!(opcodes.contains(&1));
        let consume = received
            .iter()
            .find(|(opcode, _data)| *opcode == 5)
            .expect("consume request");
        assert_eq!(consume.1, json!({ "producerId": "remote-audio" }));
        let connect = received
            .iter()
            .find(|(opcode, _data)| *opcode == 3)
            .expect("connect transport request");
        assert_eq!(connect.1["transportId"], json!("receive-transport"));
        let resume = received
            .iter()
            .find(|(opcode, _data)| *opcode == 6)
            .expect("resume request");
        assert_eq!(resume.1, json!({ "consumerId": "consumer-1" }));
    }

    session.teardown().await;
    assert!(session.is_closed());
}

#[test]
fn user_audio_mix_gain_follows_electron() {
    assert_eq!(UserAudioMix::default().gain(), 1.0);
    assert_eq!(
        UserAudioMix {
            muted: false,
            volume: 50
        }
        .gain(),
        0.5
    );
    assert_eq!(
        UserAudioMix {
            muted: false,
            volume: 300
        }
        .gain(),
        2.0
    );
    assert_eq!(
        UserAudioMix {
            muted: true,
            volume: 150
        }
        .gain(),
        0.0
    );
}

#[test]
fn push_to_talk_transmits_only_while_pressed() {
    let mut state = SessionState {
        push_to_talk: true,
        ..SessionState::default()
    };
    assert!(!state.should_transmit());
    state.push_to_talk_pressed = true;
    assert!(state.should_transmit());
    state.self_mute = true;
    assert!(!state.should_transmit());
    let voice_activity = SessionState::default();
    assert!(voice_activity.should_transmit());
}

#[test]
fn voice_volume_to_gain_follows_electron() {
    assert_eq!(voice_volume_to_gain(100), 1.0);
    assert_eq!(voice_volume_to_gain(0), 0.0);
    assert_eq!(voice_volume_to_gain(150), 1.5);
    assert_eq!(voice_volume_to_gain(500), 2.0);
    let options = VoiceSessionOptions::default();
    assert_eq!(options.microphone_volume, 100);
    assert_eq!(options.speaker_volume, 100);
}

#[test]
fn camera_layers_follow_the_captured_size() {
    let layers = |width, height| {
        camera_encodings(CameraResolution { width, height })
            .iter()
            .map(|encoding| (encoding.scale_resolution_down_by, encoding.max_bitrate))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        layers(1280, 720),
        [
            (Some(4.0), Some(120_000)),
            (Some(2.0), Some(300_000)),
            (Some(1.0), Some(1_000_000)),
        ]
    );
    assert_eq!(
        layers(640, 480),
        [(Some(2.0), Some(250_000)), (Some(1.0), Some(1_000_000))]
    );
    assert_eq!(layers(480, 640).len(), 2);
    assert!(layers(320, 240).is_empty());
}

#[test]
fn only_the_servers_video_limit_code_counts_as_the_video_limit() {
    let rejected = |code: &str| {
        SessionError::Media(HandlerError::Rejected {
            code: code.to_owned(),
            message: "rejected".to_owned(),
        })
    };
    assert!(rejected("TOO_MANY_VIDEOS").is_video_limit());
    assert!(!rejected("TOO_MANY_PRODUCERS").is_video_limit());
    assert!(!SessionError::Camera("TOO_MANY_VIDEOS".to_owned()).is_video_limit());
}
