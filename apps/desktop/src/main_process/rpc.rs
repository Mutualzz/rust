use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gpui::{App, Global};
use gpui_tokio::Tokio;
use mutualzz_client::presence::{ActivityTimestamps, PresenceActivity};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

const OPCODE_HANDSHAKE: u32 = 0;
const OPCODE_FRAME: u32 = 1;
const OPCODE_CLOSE: u32 = 2;
const OPCODE_PING: u32 = 3;
const OPCODE_PONG: u32 = 4;
const MAX_SLOTS: u32 = 10;
const MAX_STRING: usize = 128;
const MAX_ID: usize = 64;
const MAX_URL: usize = 512;
const MAX_PAYLOAD: u32 = 64 * 1024;
const HEADER_LENGTH: usize = 8;
const UNKNOWN_GAME: &str = "Unknown Game";

type Connections = Arc<Mutex<HashMap<u64, PresenceActivity>>>;

#[derive(Clone)]
pub struct RpcServer {
    connections: Connections,
}

impl RpcServer {
    pub fn activities(&self) -> Vec<PresenceActivity> {
        let connections = self
            .connections
            .lock()
            .map(|connections| connections.clone())
            .unwrap_or_default();
        let mut ordered: Vec<(u64, PresenceActivity)> = connections.into_iter().collect();
        ordered.sort_by_key(|(connection_id, _)| *connection_id);
        let mut by_key: Vec<(String, PresenceActivity)> = Vec::new();
        for (connection_id, activity) in ordered {
            let key = activity
                .application_id
                .as_deref()
                .map(str::to_lowercase)
                .filter(|key| !key.is_empty())
                .or_else(|| activity.name.as_deref().map(str::to_lowercase))
                .filter(|key| !key.is_empty())
                .unwrap_or_else(|| format!("rpc-{connection_id}"));
            match by_key.iter_mut().find(|(existing, _)| *existing == key) {
                Some(entry) => entry.1 = activity,
                None => by_key.push((key, activity)),
            }
        }
        by_key.into_iter().map(|(_, activity)| activity).collect()
    }
}

fn clamp_string(value: Option<&Value>, max: usize) -> Option<String> {
    let text = value?.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(max).collect())
}

pub fn sanitize_activity(raw: &Value, client_id: Option<&str>) -> Option<PresenceActivity> {
    let activity = raw.as_object()?;
    let application_id = clamp_string(activity.get("applicationId"), MAX_ID)
        .or_else(|| clamp_string(client_id.map(Value::from).as_ref(), MAX_ID));
    let name = clamp_string(activity.get("name"), MAX_STRING);
    if name.is_none() && application_id.is_none() {
        return None;
    }
    let timestamps = activity
        .get("timestamps")
        .and_then(Value::as_object)
        .map(|timestamps| ActivityTimestamps {
            start: timestamps
                .get("start")
                .and_then(Value::as_f64)
                .map(|value| value as i64),
            end: timestamps
                .get("end")
                .and_then(Value::as_f64)
                .map(|value| value as i64),
        })
        .filter(|timestamps| timestamps.start.is_some() || timestamps.end.is_some());
    let assets = activity
        .get("assets")
        .and_then(Value::as_object)
        .and_then(|raw_assets| {
            let mut assets = Map::new();
            for (key, max) in [
                ("largeImageUrl", MAX_URL),
                ("smallImageUrl", MAX_URL),
                ("largeText", MAX_STRING),
                ("smallText", MAX_STRING),
            ] {
                if let Some(value) = clamp_string(raw_assets.get(key), max) {
                    assets.insert(key.to_owned(), value.into());
                }
            }
            (!assets.is_empty()).then_some(assets)
        });
    let activity_type = if activity.get("type").and_then(Value::as_str) == Some("listening") {
        "listening"
    } else {
        "playing"
    };
    Some(PresenceActivity {
        activity_type: activity_type.to_owned(),
        name: Some(name.unwrap_or_else(|| UNKNOWN_GAME.to_owned())),
        application_id,
        details: clamp_string(activity.get("details"), MAX_STRING),
        state: clamp_string(activity.get("state"), MAX_STRING),
        url: clamp_string(activity.get("url"), MAX_URL),
        timestamps,
        assets,
        ..PresenceActivity::default()
    })
}

pub fn encode_frame(opcode: u32, payload: &Value) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let mut frame = Vec::with_capacity(HEADER_LENGTH + body.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

struct Connection {
    id: u64,
    handshaked: bool,
    client_id: Option<String>,
}

enum Reply {
    Frame(u32, Value),
    Close,
    Destroy,
    Nothing,
}

fn handle_payload(
    connection: &mut Connection,
    opcode: u32,
    raw: &str,
    connections: &Connections,
    updated: &watch::Sender<u64>,
) -> Reply {
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return Reply::Nothing;
    };
    match opcode {
        OPCODE_HANDSHAKE => {
            if connection.handshaked {
                return Reply::Nothing;
            }
            let Some(client_id) = clamp_string(parsed.get("clientId"), MAX_ID) else {
                return Reply::Destroy;
            };
            connection.handshaked = true;
            connection.client_id = Some(client_id);
            Reply::Frame(OPCODE_FRAME, json!({ "cmd": "READY" }))
        }
        OPCODE_PING => Reply::Frame(
            OPCODE_PONG,
            if parsed.is_object() {
                parsed
            } else {
                json!({})
            },
        ),
        OPCODE_CLOSE => Reply::Close,
        OPCODE_FRAME => {
            if !connection.handshaked {
                return Reply::Destroy;
            }
            let command = parsed
                .get("cmd")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let nonce = parsed
                .get("nonce")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let with_nonce = |mut body: Value| {
                if let (Some(nonce), Some(object)) = (&nonce, body.as_object_mut()) {
                    object.insert("nonce".to_owned(), nonce.clone().into());
                }
                body
            };
            if command != "SET_ACTIVITY" {
                return Reply::Frame(
                    OPCODE_FRAME,
                    with_nonce(json!({ "cmd": command, "data": null })),
                );
            }
            let activity = parsed
                .get("args")
                .and_then(|args| args.get("activity"))
                .filter(|activity| !activity.is_null())
                .and_then(|activity| sanitize_activity(activity, connection.client_id.as_deref()));
            if let Ok(mut connections) = connections.lock() {
                match &activity {
                    Some(activity) => {
                        connections.insert(connection.id, activity.clone());
                    }
                    None => {
                        connections.remove(&connection.id);
                    }
                }
            }
            let data = activity
                .as_ref()
                .and_then(|activity| serde_json::to_value(activity).ok())
                .unwrap_or(Value::Null);
            updated.send_modify(|generation| *generation += 1);
            Reply::Frame(
                OPCODE_FRAME,
                with_nonce(json!({ "cmd": "SET_ACTIVITY", "data": data })),
            )
        }
        _ => Reply::Nothing,
    }
}

async fn serve_connection<Stream: AsyncRead + AsyncWrite + Unpin>(
    mut stream: Stream,
    id: u64,
    connections: Connections,
    updated: watch::Sender<u64>,
) {
    let mut connection = Connection {
        id,
        handshaked: false,
        client_id: None,
    };
    loop {
        let mut header = [0_u8; HEADER_LENGTH];
        if stream.read_exact(&mut header).await.is_err() {
            break;
        }
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if length > MAX_PAYLOAD {
            break;
        }
        let mut body = vec![0_u8; length as usize];
        if stream.read_exact(&mut body).await.is_err() {
            break;
        }
        let raw = String::from_utf8_lossy(&body);
        match handle_payload(&mut connection, opcode, &raw, &connections, &updated) {
            Reply::Frame(reply_opcode, payload) => {
                if stream
                    .write_all(&encode_frame(reply_opcode, &payload))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Reply::Close | Reply::Destroy => break,
            Reply::Nothing => {}
        }
    }
    let had_activity = connections
        .lock()
        .map(|mut connections| connections.remove(&id).is_some())
        .unwrap_or(false);
    if had_activity {
        updated.send_modify(|generation| *generation += 1);
    }
}

static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(windows)]
async fn listen(connections: Connections, updated: watch::Sender<u64>) {
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut bound = None;
    for slot in 0..MAX_SLOTS {
        let path = format!(r"\\.\pipe\mutualzz-ipc-{slot}");
        if let Ok(server) = ServerOptions::new().first_pipe_instance(true).create(&path) {
            bound = Some((path, server));
            break;
        }
    }
    let Some((path, mut server)) = bound else {
        eprintln!("Failed to start Mutualzz RPC: no free pipe slot");
        return;
    };
    eprintln!("Mutualzz RPC listening on {path}");
    loop {
        if server.connect().await.is_err() {
            continue;
        }
        let Ok(next) = ServerOptions::new().create(&path) else {
            break;
        };
        let connected = std::mem::replace(&mut server, next);
        let id = NEXT_CONNECTION_ID.fetch_add(1, Ordering::Relaxed);
        tokio::spawn(serve_connection(
            connected,
            id,
            connections.clone(),
            updated.clone(),
        ));
    }
}

#[cfg(unix)]
async fn listen(connections: Connections, updated: watch::Sender<u64>) {
    use tokio::net::UnixListener;

    for slot in 0..MAX_SLOTS {
        let path = format!("/tmp/mutualzz-ipc-{slot}");
        if tokio::net::UnixStream::connect(&path).await.is_ok() {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else {
            continue;
        };
        eprintln!("Mutualzz RPC listening on {path}");
        while let Ok((stream, _)) = listener.accept().await {
            let id = NEXT_CONNECTION_ID.fetch_add(1, Ordering::Relaxed);
            tokio::spawn(serve_connection(
                stream,
                id,
                connections.clone(),
                updated.clone(),
            ));
        }
        return;
    }
    eprintln!("Failed to start Mutualzz RPC: no free socket slot");
}

struct RpcState {
    server: RpcServer,
    updates: watch::Receiver<u64>,
}

impl Global for RpcState {}

pub fn init(cx: &mut App) {
    let connections: Connections = Arc::new(Mutex::new(HashMap::new()));
    let (updated, updates) = watch::channel(0);
    Tokio::spawn(cx, listen(connections.clone(), updated)).detach();
    cx.set_global(RpcState {
        server: RpcServer { connections },
        updates,
    });
}

pub fn server(cx: &App) -> Option<(RpcServer, watch::Receiver<u64>)> {
    cx.try_global::<RpcState>()
        .map(|state| (state.server.clone(), state.updates.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activities_are_clamped_and_default_to_the_client_id() {
        let long_name = "x".repeat(200);
        let activity = sanitize_activity(
            &json!({ "name": long_name, "details": "  ", "type": "watching", "timestamps": { "start": 5 } }),
            Some("12345"),
        )
        .unwrap();
        assert_eq!(activity.activity_type, "playing");
        assert_eq!(activity.name.as_deref().map(str::len), Some(MAX_STRING));
        assert_eq!(activity.application_id.as_deref(), Some("12345"));
        assert_eq!(activity.details, None);
        assert_eq!(activity.timestamps.unwrap().start, Some(5));
        assert!(sanitize_activity(&json!({}), None).is_none());
        assert_eq!(
            sanitize_activity(&json!({}), Some("1"))
                .unwrap()
                .name
                .as_deref(),
            Some(UNKNOWN_GAME)
        );
    }

    #[test]
    fn frames_are_little_endian_opcode_and_length() {
        let frame = encode_frame(OPCODE_FRAME, &json!({ "cmd": "READY" }));
        assert_eq!(&frame[0..4], &1_u32.to_le_bytes());
        assert_eq!(
            u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize,
            frame.len() - 8
        );
    }

    #[test]
    fn handshake_then_set_activity_stores_it() {
        let connections: Connections = Arc::new(Mutex::new(HashMap::new()));
        let (updated, receiver) = watch::channel(0);
        let mut connection = Connection {
            id: 7,
            handshaked: false,
            client_id: None,
        };
        assert!(matches!(
            handle_payload(&mut connection, OPCODE_FRAME, "{}", &connections, &updated),
            Reply::Destroy
        ));
        assert!(matches!(
            handle_payload(
                &mut connection,
                OPCODE_HANDSHAKE,
                r#"{"clientId":"42"}"#,
                &connections,
                &updated
            ),
            Reply::Frame(OPCODE_FRAME, _)
        ));
        let reply = handle_payload(
            &mut connection,
            OPCODE_FRAME,
            r#"{"cmd":"SET_ACTIVITY","nonce":"n","args":{"activity":{"name":"Game"}}}"#,
            &connections,
            &updated,
        );
        let Reply::Frame(_, body) = reply else {
            panic!("expected a frame");
        };
        assert_eq!(body["nonce"], "n");
        assert_eq!(*receiver.borrow(), 1);
        let server = RpcServer { connections };
        assert_eq!(server.activities()[0].application_id.as_deref(), Some("42"));
    }
}
