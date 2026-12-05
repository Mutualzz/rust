use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use mutualzz_protocol::{GatewayFrame, HelloPayload, IdentifyPayload, Opcode, ResumePayload};
use serde_json::Value;
use std::collections::HashMap;
use tokio::net::TcpStream;

use mutualzz_protocol::{LazyRequestPayload, MAX_MEMBER_LIST_WINDOW_CHUNKS};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::{Instant, interval_at, sleep};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::USER_AGENT;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Writer = SplitSink<Socket, Message>;

const CLOSE_INVALID_SESSION: u16 = 4001;
const CLOSE_AUTHENTICATION_FAILED: u16 = 4004;
const CLOSE_FORCE_LOGOUT: u16 = 4010;
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Debug)]
pub enum GatewayEvent {
    Dispatch {
        name: String,
        sequence: Option<u64>,
        data: Value,
    },
    Opened,
    Status(ConnectionStatus),
    AuthenticationFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayCommand {
    SubscribeMemberList {
        space_id: String,
        channel_id: String,
        chunks: Vec<usize>,
    },
    UpdatePresence {
        status: String,
        activities: Vec<serde_json::Value>,
        persist: bool,
    },
    SchedulePresence {
        status: String,
        duration_ms: i64,
    },
    ClearPresenceSchedule,
    ScheduleCustomStatus {
        text: String,
        emoji: Option<serde_json::Value>,
        duration_ms: i64,
    },
    ClearCustomStatusSchedule,
    RequestLyrics {
        nonce: String,
        track_name: String,
        artist_name: String,
        duration_ms: i64,
    },
    Request {
        opcode: Opcode,
        nonce: String,
        fields: serde_json::Value,
    },
    UploadActivityArt {
        nonce: String,
        image: String,
    },
    SubscribeUser {
        user_id: String,
    },
    SubscribeInventory {
        bridge_id: String,
        minecraft_uuid: String,
    },
    UnsubscribeInventory {
        bridge_id: String,
        minecraft_uuid: String,
    },
    UnsubscribeUser {
        user_id: String,
    },
    StartTyping {
        channel_id: String,
    },
}

const PRESENCE_DEVICE: &str = "desktop";

fn presence_update_frame(
    status: &str,
    activities: &[serde_json::Value],
    persist: bool,
) -> Result<GatewayFrame> {
    Ok(GatewayFrame::new(
        Opcode::PresenceUpdate,
        serde_json::json!({
            "presence": {
                "status": status,
                "device": PRESENCE_DEVICE,
                "activities": activities,
            },
            "persist": persist,
        }),
    )?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MemberListWindowRequest {
    channel_id: String,
    chunks: Vec<usize>,
}

type MemberListWindows = HashMap<String, MemberListWindowRequest>;

#[derive(Default)]
struct UserSubscriptions {
    counts: HashMap<String, usize>,
}

impl UserSubscriptions {
    fn subscribe(&mut self, user_id: &str) -> bool {
        let count = self.counts.entry(user_id.to_owned()).or_insert(0);
        *count += 1;
        *count == 1
    }

    fn unsubscribe(&mut self, user_id: &str) -> bool {
        match self.counts.get_mut(user_id) {
            Some(count) if *count > 1 => {
                *count -= 1;
                false
            }
            _ => {
                self.counts.remove(user_id);
                true
            }
        }
    }

    fn user_ids(&self) -> impl Iterator<Item = &String> {
        self.counts.keys()
    }
}

#[derive(Default)]
struct Subscriptions {
    member_lists: MemberListWindows,
    users: UserSubscriptions,
    inventories: UserSubscriptions,
}

fn inventory_subscription_key(bridge_id: &str, minecraft_uuid: &str) -> String {
    format!("{bridge_id}:{}", minecraft_uuid.to_lowercase())
}

fn inventory_frame(opcode: Opcode, key: &str) -> Result<GatewayFrame> {
    let (bridge_id, minecraft_uuid) = key.split_once(':').unwrap_or((key, ""));
    Ok(GatewayFrame::new(
        opcode,
        serde_json::json!({ "bridgeId": bridge_id, "minecraftUuid": minecraft_uuid }),
    )?)
}

fn normalize_chunks(chunks: Vec<usize>) -> Vec<usize> {
    let mut normalized = chunks;
    normalized.sort_unstable();
    normalized.dedup();
    normalized.truncate(MAX_MEMBER_LIST_WINDOW_CHUNKS);
    normalized
}

fn lazy_request_frame(space_id: &str, window: &MemberListWindowRequest) -> Result<GatewayFrame> {
    Ok(GatewayFrame::new(
        Opcode::LazyRequest,
        LazyRequestPayload {
            space_id: space_id.to_owned(),
            channel_id: window.channel_id.clone(),
            chunks: window.chunks.clone(),
        },
    )?)
}

#[derive(Default)]
struct ResumeState {
    session_id: Option<String>,
    last_sequence: Option<u64>,
}

impl ResumeState {
    fn clear(&mut self) {
        self.session_id = None;
        self.last_sequence = None;
    }
}

enum ConnectionEnd {
    Reconnect,
    AuthenticationFailed,
    ReceiverDropped,
}

pub async fn run_gateway(
    gateway_url: String,
    token: String,
    events: UnboundedSender<GatewayEvent>,
    mut commands: UnboundedReceiver<GatewayCommand>,
) -> Result<()> {
    let mut resume_state = ResumeState::default();
    let mut subscriptions = Subscriptions::default();
    let mut failed_attempts: u32 = 0;

    loop {
        let status = if failed_attempts == 0 && resume_state.session_id.is_none() {
            ConnectionStatus::Connecting
        } else {
            ConnectionStatus::Reconnecting
        };
        if events.send(GatewayEvent::Status(status)).is_err() {
            return Ok(());
        }

        let outcome = run_connection(
            &gateway_url,
            &token,
            &mut resume_state,
            &events,
            &mut commands,
            &mut subscriptions,
            &mut failed_attempts,
        )
        .await;

        match outcome {
            Ok(ConnectionEnd::ReceiverDropped) => return Ok(()),
            Ok(ConnectionEnd::AuthenticationFailed) => {
                let _ = events.send(GatewayEvent::AuthenticationFailed);
                return Ok(());
            }
            Ok(ConnectionEnd::Reconnect) => {}
            Err(error) => eprintln!("gateway connection error: {error:#}"),
        }

        failed_attempts = failed_attempts.saturating_add(1);
        sleep(with_jitter(
            backoff_delay(failed_attempts),
            random_fraction(),
        ))
        .await;
    }
}

fn backoff_delay(failed_attempts: u32) -> Duration {
    let doublings = failed_attempts.saturating_sub(1).min(8);
    (RECONNECT_DELAY * (1 << doublings)).min(MAX_BACKOFF)
}

fn random_fraction() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    random as f64 / u64::MAX as f64
}

fn with_jitter(delay: Duration, fraction: f64) -> Duration {
    delay.mul_f64(0.5 + fraction)
}

async fn run_connection(
    gateway_url: &str,
    token: &str,
    resume_state: &mut ResumeState,
    events: &UnboundedSender<GatewayEvent>,
    commands: &mut UnboundedReceiver<GatewayCommand>,
    subscriptions: &mut Subscriptions,
    failed_attempts: &mut u32,
) -> Result<ConnectionEnd> {
    let mut request = format!("{gateway_url}/?encoding=json&compress={GATEWAY_COMPRESSION}")
        .into_client_request()?;
    request
        .headers_mut()
        .insert(USER_AGENT, crate::rest::USER_AGENT.parse()?);

    let (socket, _response) = connect_async(request)
        .await
        .context("connecting to the gateway")?;
    let (mut writer, mut reader) = socket.split();
    if events.send(GatewayEvent::Opened).is_err() {
        return Ok(ConnectionEnd::ReceiverDropped);
    }

    let hello_message = reader
        .next()
        .await
        .context("gateway closed before Hello")??;
    let hello_frame = parse_frame(hello_message)?.context("first message was not a frame")?;
    if hello_frame.op != Opcode::Hello {
        bail!("expected Hello, got {:?}", hello_frame.op);
    }
    let hello: HelloPayload = serde_json::from_value(hello_frame.d.context("Hello had no data")?)?;

    let handshake = match &resume_state.session_id {
        Some(session_id) => GatewayFrame::new(
            Opcode::Resume,
            ResumePayload {
                token: token.to_owned(),
                session_id: session_id.clone(),
                seq: resume_state.last_sequence,
            },
        )?,
        None => GatewayFrame::new(
            Opcode::Identify,
            IdentifyPayload {
                token: token.to_owned(),
            },
        )?,
    };
    send_frame(&mut writer, &handshake).await?;

    let heartbeat_period = Duration::from_millis(hello.heartbeat_interval);
    let mut heartbeat = interval_at(Instant::now() + heartbeat_period, heartbeat_period);
    let mut awaiting_heartbeat_ack = false;

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if awaiting_heartbeat_ack {
                    return Ok(ConnectionEnd::Reconnect);
                }
                awaiting_heartbeat_ack = true;
                send_heartbeat(&mut writer, resume_state.last_sequence).await?;
            }
            command = commands.recv() => {
                let Some(command) = command else {
                    return Ok(ConnectionEnd::ReceiverDropped);
                };
                match command {
                    GatewayCommand::SubscribeMemberList { space_id, channel_id, chunks } => {
                        let chunks = normalize_chunks(chunks);
                        if chunks.is_empty() {
                            continue;
                        }
                        let window = MemberListWindowRequest { channel_id, chunks };
                        if subscriptions.member_lists.get(&space_id) == Some(&window) {
                            continue;
                        }
                        send_frame(&mut writer, &lazy_request_frame(&space_id, &window)?).await?;
                        subscriptions.member_lists.insert(space_id, window);
                    }
                    GatewayCommand::UpdatePresence { status, activities, persist } => {
                        send_frame(&mut writer, &presence_update_frame(&status, &activities, persist)?).await?;
                    }
                    GatewayCommand::SchedulePresence { status, duration_ms } => {
                        let frame = GatewayFrame::new(
                            Opcode::PresenceScheduleSet,
                            serde_json::json!({ "status": status, "durationMs": duration_ms }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::ClearPresenceSchedule => {
                        let frame = GatewayFrame::new(Opcode::PresenceScheduleClear, serde_json::json!({}))?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::ScheduleCustomStatus { text, emoji, duration_ms } => {
                        let frame = GatewayFrame::new(
                            Opcode::CustomStatusScheduleSet,
                            serde_json::json!({ "text": text, "emoji": emoji, "durationMs": duration_ms }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::RequestLyrics { nonce, track_name, artist_name, duration_ms } => {
                        let frame = GatewayFrame::new(
                            Opcode::LyricsRequest,
                            serde_json::json!({
                                "nonce": nonce,
                                "trackName": track_name,
                                "artistName": artist_name,
                                "durationMs": duration_ms,
                            }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::ClearCustomStatusSchedule => {
                        let frame = GatewayFrame::new(Opcode::CustomStatusScheduleClear, serde_json::json!({}))?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::StartTyping { channel_id } => {
                        let frame = GatewayFrame::new(
                            Opcode::TypingStart,
                            serde_json::json!({ "channelId": channel_id }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::SubscribeUser { user_id } => {
                        if !subscriptions.users.subscribe(&user_id) {
                            continue;
                        }
                        let frame = GatewayFrame::new(
                            Opcode::SubscribeUser,
                            serde_json::json!({ "userId": user_id }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::UnsubscribeUser { user_id } => {
                        if !subscriptions.users.unsubscribe(&user_id) {
                            continue;
                        }
                        let frame = GatewayFrame::new(
                            Opcode::UnsubscribeUser,
                            serde_json::json!({ "userId": user_id }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::SubscribeInventory { bridge_id, minecraft_uuid } => {
                        let key = inventory_subscription_key(&bridge_id, &minecraft_uuid);
                        if !subscriptions.inventories.subscribe(&key) {
                            continue;
                        }
                        send_frame(&mut writer, &inventory_frame(Opcode::InventorySubscribe, &key)?)
                            .await?;
                    }
                    GatewayCommand::UnsubscribeInventory { bridge_id, minecraft_uuid } => {
                        let key = inventory_subscription_key(&bridge_id, &minecraft_uuid);
                        if !subscriptions.inventories.unsubscribe(&key) {
                            continue;
                        }
                        send_frame(&mut writer, &inventory_frame(Opcode::InventoryUnsubscribe, &key)?)
                            .await?;
                    }
                    GatewayCommand::Request { opcode, nonce, mut fields } => {
                        if let Some(object) = fields.as_object_mut() {
                            object.insert("nonce".to_owned(), serde_json::Value::String(nonce));
                        }
                        let frame = GatewayFrame::new(opcode, fields)?;
                        send_frame(&mut writer, &frame).await?;
                    }
                    GatewayCommand::UploadActivityArt { nonce, image } => {
                        let frame = GatewayFrame::new(
                            Opcode::ActivityArtUpload,
                            serde_json::json!({ "nonce": nonce, "image": image }),
                        )?;
                        send_frame(&mut writer, &frame).await?;
                    }
                }
            }
            incoming = reader.next() => {
                let Some(message) = incoming else {
                    return Ok(ConnectionEnd::Reconnect);
                };
                let message = message?;
                if let Message::Close(close_frame) = &message {
                    let close_code = close_frame.as_ref().map(|frame| u16::from(frame.code));
                    return Ok(connection_end_for_close(close_code, resume_state));
                }
                let Some(frame) = parse_frame(message)? else {
                    continue;
                };
                if let Some(sequence) = frame.s {
                    resume_state.last_sequence = Some(sequence);
                }
                match frame.op {
                    Opcode::Dispatch => {
                        let name = frame.t.unwrap_or_default();
                        let data = frame.d.unwrap_or_default();
                        if name == "READY" {
                            resume_state.session_id = data
                                .get("sessionId")
                                .and_then(Value::as_str)
                                .map(str::to_owned);
                        }
                        if name == "READY" || name == "RESUME" {
                            *failed_attempts = 0;
                            for (space_id, window) in subscriptions.member_lists.iter() {
                                send_frame(&mut writer, &lazy_request_frame(space_id, window)?)
                                    .await?;
                            }
                            for user_id in subscriptions.users.user_ids() {
                                let frame = GatewayFrame::new(
                                    Opcode::SubscribeUser,
                                    serde_json::json!({ "userId": user_id }),
                                )?;
                                send_frame(&mut writer, &frame).await?;
                            }
                            for key in subscriptions.inventories.user_ids() {
                                send_frame(&mut writer, &inventory_frame(Opcode::InventorySubscribe, key)?)
                                    .await?;
                            }
                            if events
                                .send(GatewayEvent::Status(ConnectionStatus::Connected))
                                .is_err()
                            {
                                return Ok(ConnectionEnd::ReceiverDropped);
                            }
                        }
                        let event = GatewayEvent::Dispatch {
                            name,
                            sequence: frame.s,
                            data,
                        };
                        if events.send(event).is_err() {
                            return Ok(ConnectionEnd::ReceiverDropped);
                        }
                    }
                    Opcode::HeartbeatAck => awaiting_heartbeat_ack = false,
                    Opcode::Heartbeat => {
                        send_heartbeat(&mut writer, resume_state.last_sequence).await?;
                    }
                    Opcode::Reconnect => return Ok(ConnectionEnd::Reconnect),
                    Opcode::InvalidSession => resume_state.clear(),
                    _ => {}
                }
            }
        }
    }
}

fn connection_end_for_close(
    close_code: Option<u16>,
    resume_state: &mut ResumeState,
) -> ConnectionEnd {
    match close_code {
        Some(CLOSE_AUTHENTICATION_FAILED | CLOSE_FORCE_LOGOUT) => {
            ConnectionEnd::AuthenticationFailed
        }
        Some(CLOSE_INVALID_SESSION) => {
            resume_state.clear();
            ConnectionEnd::Reconnect
        }
        _ => ConnectionEnd::Reconnect,
    }
}

const GATEWAY_COMPRESSION: &str = if cfg!(debug_assertions) {
    "none"
} else {
    "zlib-stream"
};
const ZLIB_LEVEL: u32 = 6;

fn uses_zlib() -> bool {
    GATEWAY_COMPRESSION == "zlib-stream"
}

fn inflate(bytes: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut decoded = Vec::new();
    flate2::read::ZlibDecoder::new(bytes).read_to_end(&mut decoded)?;
    Ok(decoded)
}

fn deflate(bytes: &[u8]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut encoder =
        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(ZLIB_LEVEL));
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

fn parse_frame(message: Message) -> Result<Option<GatewayFrame>> {
    let frame = match message {
        Message::Text(text) => serde_json::from_str(text.as_str())?,
        Message::Binary(bytes) if uses_zlib() => serde_json::from_slice(&inflate(&bytes)?)?,
        Message::Binary(bytes) => serde_json::from_slice(&bytes)?,
        _ => return Ok(None),
    };
    Ok(Some(frame))
}

async fn send_heartbeat(writer: &mut Writer, last_sequence: Option<u64>) -> Result<()> {
    send_frame(
        writer,
        &GatewayFrame::new(Opcode::Heartbeat, last_sequence)?,
    )
    .await
}

async fn send_frame(writer: &mut Writer, frame: &GatewayFrame) -> Result<()> {
    let json = serde_json::to_string(frame)?;
    if uses_zlib() {
        writer
            .send(Message::Binary(deflate(json.as_bytes())?.into()))
            .await?;
    } else {
        writer.send(Message::Text(json.into())).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn zlib_frames_round_trip_like_pako() {
        let json = br#"{"op":1,"d":null}"#;
        let compressed = super::deflate(json).unwrap();
        assert_eq!(&compressed[..2], &[0x78, 0x9c]);
        assert_eq!(super::inflate(&compressed).unwrap(), json);
    }

    use super::*;

    #[test]
    fn user_subscriptions_are_reference_counted() {
        let mut users = UserSubscriptions::default();
        assert!(users.subscribe("1"));
        assert!(!users.subscribe("1"));
        assert!(!users.unsubscribe("1"));
        assert!(users.unsubscribe("1"));
        assert_eq!(users.user_ids().count(), 0);
        assert!(users.unsubscribe("2"));
    }

    #[test]
    fn backoff_grows_and_caps() {
        let delays: Vec<u64> = (1..=8)
            .map(|attempt| backoff_delay(attempt).as_secs())
            .collect();
        assert_eq!(delays, [5, 10, 20, 30, 30, 30, 30, 30]);
    }

    #[test]
    fn jitter_spreads_the_delay_from_half_to_one_and_a_half() {
        let delay = Duration::from_secs(10);
        assert_eq!(with_jitter(delay, 0.0), Duration::from_secs(5));
        assert_eq!(with_jitter(delay, 1.0), Duration::from_secs(15));
        let fractions: Vec<f64> = (0..50).map(|_attempt| random_fraction()).collect();
        assert!(
            fractions
                .iter()
                .all(|fraction| (0.0..=1.0).contains(fraction))
        );
        assert!(fractions.iter().any(|fraction| *fraction != fractions[0]));
    }

    #[test]
    fn close_codes_map_to_the_right_outcome() {
        let mut resume_state = ResumeState {
            session_id: Some("session".to_owned()),
            last_sequence: Some(5),
        };
        assert!(matches!(
            connection_end_for_close(Some(CLOSE_AUTHENTICATION_FAILED), &mut resume_state),
            ConnectionEnd::AuthenticationFailed
        ));
        assert!(matches!(
            connection_end_for_close(Some(1006), &mut resume_state),
            ConnectionEnd::Reconnect
        ));
        assert!(resume_state.session_id.is_some());
        assert!(matches!(
            connection_end_for_close(Some(CLOSE_INVALID_SESSION), &mut resume_state),
            ConnectionEnd::Reconnect
        ));
        assert!(resume_state.session_id.is_none());
    }

    #[test]
    fn member_list_chunks_are_deduped_sorted_and_capped() {
        assert_eq!(
            normalize_chunks(vec![3, 1, 1, 0, 7, 5, 9]),
            vec![0, 1, 3, 5, 7]
        );
    }
}
