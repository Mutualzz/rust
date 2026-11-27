use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;

async fn serve(produce_failures: u32) -> (String, Arc<AtomicU32>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let produce_attempts = Arc::new(AtomicU32::new(0));
    let attempts = produce_attempts.clone();
    tokio::spawn(async move {
        let (stream, _peer) = listener.accept().await.expect("accept");
        let mut socket = accept_async(stream).await.expect("handshake");
        socket
            .send(Message::text(
                json!({
                    "op": "VOICE_NEW_PRODUCER",
                    "data": { "producerId": "producer-1", "userId": "42", "kind": "video", "mediaKind": "camera", "videoOrientation": 90 }
                })
                .to_string(),
            ))
            .await
            .expect("push");
        while let Some(Ok(message)) = socket.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let envelope: Value = serde_json::from_str(text.as_str()).expect("json");
            let id = envelope["id"].clone();
            let reply = match envelope["op"].as_u64() {
                Some(9) => {
                    json!({ "id": id, "ok": true, "data": { "rtpCapabilities": { "codecs": [] } } })
                }
                Some(4) => {
                    if attempts.fetch_add(1, Ordering::SeqCst) < produce_failures {
                        json!({ "id": id, "ok": false, "error": { "code": "VOICE_STATE_NOT_FOUND", "message": "Voice state not found" } })
                    } else {
                        json!({ "id": id, "ok": true, "data": { "producerId": "mine" } })
                    }
                }
                Some(8) => {
                    socket
                        .send(Message::text(json!({ "id": id, "ok": true }).to_string()))
                        .await
                        .expect("leave reply");
                    let _ = socket.close(None).await;
                    return;
                }
                Some(0) => continue,
                _ => {
                    json!({ "id": id, "ok": false, "error": { "code": "UNKNOWN_OPCODE", "message": "Unknown opcode" } })
                }
            };
            socket
                .send(Message::text(reply.to_string()))
                .await
                .expect("reply");
        }
    });
    (format!("ws://{address}"), produce_attempts)
}

#[tokio::test]
async fn requests_resolve_and_pushes_are_parsed() {
    let (endpoint, _attempts) = serve(0).await;
    let (socket, mut pushes) = VoiceSocket::connect(&endpoint).await.expect("connect");
    let auth = socket
        .request(VoiceOpcode::Authenticate, json!({ "token": "token" }))
        .await
        .expect("auth");
    assert_eq!(auth["rtpCapabilities"], json!({ "codecs": [] }));
    assert_eq!(
        pushes.recv().await,
        Some(VoicePush::NewProducer(NewProducer {
            producer_id: "producer-1".to_owned(),
            user_id: "42".to_owned(),
            media_kind: MediaKind::Camera,
            video_orientation: Some(90),
        }))
    );
    let error = socket
        .request(VoiceOpcode::CloseProducer, json!({ "producerId": "x" }))
        .await
        .expect_err("server error");
    assert_eq!(
        error,
        VoiceRpcError::Server {
            code: Some("UNKNOWN_OPCODE".to_owned()),
            message: "Unknown opcode".to_owned()
        }
    );
}

#[tokio::test]
async fn produce_retries_while_the_voice_state_is_missing() {
    let (endpoint, attempts) = serve(2).await;
    let (socket, _pushes) = VoiceSocket::connect(&endpoint).await.expect("connect");
    let produced = socket
        .request_with_retry(VoiceOpcode::Produce, json!({}))
        .await
        .expect("produce");
    assert_eq!(produced["producerId"], "mine");
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn unanswered_requests_time_out_and_close_is_reported() {
    let (endpoint, _attempts) = serve(0).await;
    let (socket, mut pushes) = VoiceSocket::connect(&endpoint).await.expect("connect");
    let timed_out = socket
        .request_with_timeout(
            VoiceOpcode::GetRtpCapabilities,
            json!({}),
            Duration::from_millis(50),
        )
        .await
        .expect_err("timeout");
    assert_eq!(
        timed_out,
        VoiceRpcError::TimedOut(VoiceOpcode::GetRtpCapabilities)
    );
    socket
        .request(VoiceOpcode::Leave, json!({}))
        .await
        .expect("leave");
    let mut closed = None;
    while let Some(push) = pushes.recv().await {
        if let VoicePush::Closed { .. } = push {
            closed = Some(push);
            break;
        }
    }
    assert!(closed.is_some());
}
