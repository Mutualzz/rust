use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use mutualzz_protocol::{GatewayFrame, HelloPayload, IdentifyPayload, Opcode, ResumePayload};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedSender;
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
    Status(ConnectionStatus),
    AuthenticationFailed,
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
) -> Result<()> {
    let mut resume_state = ResumeState::default();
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
        sleep(backoff_delay(failed_attempts)).await;
    }
}

fn backoff_delay(failed_attempts: u32) -> Duration {
    let seconds = 1u64 << failed_attempts.min(5).saturating_sub(1);
    Duration::from_secs(seconds).min(MAX_BACKOFF)
}

async fn run_connection(
    gateway_url: &str,
    token: &str,
    resume_state: &mut ResumeState,
    events: &UnboundedSender<GatewayEvent>,
    failed_attempts: &mut u32,
) -> Result<ConnectionEnd> {
    let mut request =
        format!("{gateway_url}/?encoding=json&compress=none").into_client_request()?;
    request
        .headers_mut()
        .insert(USER_AGENT, "MutualzzDesktop/0.1".parse()?);

    let (socket, _response) = connect_async(request)
        .await
        .context("connecting to the gateway")?;
    let (mut writer, mut reader) = socket.split();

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

fn parse_frame(message: Message) -> Result<Option<GatewayFrame>> {
    let frame = match message {
        Message::Text(text) => serde_json::from_str(text.as_str())?,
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
    writer.send(Message::Text(json.into())).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        let delays: Vec<u64> = (1..=8)
            .map(|attempt| backoff_delay(attempt).as_secs())
            .collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 16, 16, 16]);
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
}
