use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
const PRODUCE_RETRIES: u32 = 4;
const RETRY_STEP: Duration = Duration::from_millis(100);
const VOICE_STATE_NOT_FOUND: &str = "Voice state not found";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VoiceOpcode {
    GetRtpCapabilities = 0,
    SetRtpCapabilities = 1,
    CreateTransport = 2,
    ConnectTransport = 3,
    Produce = 4,
    Consume = 5,
    ResumeConsumer = 6,
    CloseProducer = 7,
    Leave = 8,
    Authenticate = 9,
    CloseConsumer = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Audio,
    Camera,
    Screen,
    ScreenAudio,
}

impl MediaKind {
    pub fn from_wire(value: Option<&str>) -> Self {
        match value {
            Some("screen") => Self::Screen,
            Some("screen-audio") => Self::ScreenAudio,
            Some("camera") => Self::Camera,
            _ => Self::Audio,
        }
    }

    pub fn as_wire(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Camera => "camera",
            Self::Screen => "screen",
            Self::ScreenAudio => "screen-audio",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProducer {
    pub producer_id: String,
    pub user_id: String,
    pub media_kind: MediaKind,
    pub video_orientation: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicePush {
    NewProducer(NewProducer),
    ProducerClosed { producer_id: String },
    PeerJoined { user_id: String },
    PeerLeft { user_id: String },
    Closed { code: Option<u16>, reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceRpcError {
    NotConnected,
    TimedOut(VoiceOpcode),
    Server {
        code: Option<String>,
        message: String,
    },
    Disconnected,
}

impl fmt::Display for VoiceRpcError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConnected => formatter.write_str("Voice socket not connected"),
            Self::TimedOut(opcode) => write!(formatter, "Voice RPC timed out: {}", *opcode as u8),
            Self::Server { message, .. } => formatter.write_str(message),
            Self::Disconnected => formatter.write_str("Voice disconnected"),
        }
    }
}

impl std::error::Error for VoiceRpcError {}

type PendingRequests = Arc<Mutex<HashMap<String, oneshot::Sender<Result<Value, VoiceRpcError>>>>>;

#[derive(Clone)]
pub struct VoiceSocket {
    outgoing: mpsc::UnboundedSender<Message>,
    pending: PendingRequests,
    next_id: Arc<AtomicU64>,
}

fn id_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn parse_push(opcode: &str, data: &Value) -> Option<VoicePush> {
    let text = |key: &str| data.get(key).and_then(id_string);
    match opcode {
        "VOICE_PRODUCER_CLOSED" => Some(VoicePush::ProducerClosed {
            producer_id: text("producerId")?,
        }),
        "VOICE_PEER_LEFT" => Some(VoicePush::PeerLeft {
            user_id: text("userId")?,
        }),
        "VOICE_PEER_JOINED" => Some(VoicePush::PeerJoined {
            user_id: text("userId")?,
        }),
        "VOICE_NEW_PRODUCER" => Some(VoicePush::NewProducer(NewProducer {
            producer_id: text("producerId")?,
            user_id: text("userId")?,
            media_kind: MediaKind::from_wire(data.get("mediaKind").and_then(Value::as_str)),
            video_orientation: data
                .get("videoOrientation")
                .and_then(Value::as_u64)
                .and_then(|orientation| u16::try_from(orientation).ok())
                .filter(|orientation| [0, 90, 180, 270].contains(orientation)),
        })),
        _ => None,
    }
}

async fn handle_text(
    text: &str,
    pending: &PendingRequests,
    pushes: &mpsc::UnboundedSender<VoicePush>,
) {
    let Ok(envelope) = serde_json::from_str::<Value>(text) else {
        return;
    };
    let id = envelope.get("id").filter(|id| !id.is_null());
    if id.is_none() {
        if let Some(opcode) = envelope.get("op").and_then(Value::as_str) {
            let data = envelope.get("data").cloned().unwrap_or(Value::Null);
            if let Some(push) = parse_push(opcode, &data) {
                let _ = pushes.send(push);
            }
        }
        return;
    }
    let Some(id) = id.and_then(id_string) else {
        return;
    };
    let Some(sender) = pending.lock().await.remove(&id) else {
        return;
    };
    let result = if envelope.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(envelope
            .get("data")
            .filter(|data| !data.is_null())
            .cloned()
            .unwrap_or_else(|| json!({})))
    } else {
        let error = envelope.get("error");
        Err(VoiceRpcError::Server {
            code: error
                .and_then(|error| error.get("code"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            message: error
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Voice RPC error")
                .to_owned(),
        })
    };
    let _ = sender.send(result);
}

impl VoiceSocket {
    pub async fn connect(
        endpoint: &str,
    ) -> Result<(Self, mpsc::UnboundedReceiver<VoicePush>), tokio_tungstenite::tungstenite::Error>
    {
        let (socket, _response) = connect_async(endpoint).await?;
        let (mut writer, mut reader) = socket.split();
        let (outgoing, mut outgoing_receiver) = mpsc::unbounded_channel::<Message>();
        let (pushes, push_receiver) = mpsc::unbounded_channel();
        let pending: PendingRequests = Arc::default();

        tokio::spawn(async move {
            while let Some(message) = outgoing_receiver.recv().await {
                let is_close = matches!(message, Message::Close(_));
                if writer.send(message).await.is_err() || is_close {
                    return;
                }
            }
            let _ = writer
                .send(Message::Close(Some(CloseFrame {
                    code: CloseCode::Normal,
                    reason: "superseded".into(),
                })))
                .await;
        });

        let reader_pending = pending.clone();
        tokio::spawn(async move {
            let mut close = VoicePush::Closed {
                code: None,
                reason: String::new(),
            };
            while let Some(message) = reader.next().await {
                match message {
                    Ok(Message::Text(text)) => {
                        handle_text(text.as_str(), &reader_pending, &pushes).await
                    }
                    Ok(Message::Binary(bytes)) => {
                        if let Ok(text) = std::str::from_utf8(&bytes) {
                            handle_text(text, &reader_pending, &pushes).await;
                        }
                    }
                    Ok(Message::Close(frame)) => {
                        if let Some(frame) = frame {
                            close = VoicePush::Closed {
                                code: Some(u16::from(frame.code)),
                                reason: frame.reason.to_string(),
                            };
                        }
                        break;
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            for (_id, sender) in reader_pending.lock().await.drain() {
                let _ = sender.send(Err(VoiceRpcError::Disconnected));
            }
            let _ = pushes.send(close);
        });

        Ok((
            Self {
                outgoing,
                pending,
                next_id: Arc::new(AtomicU64::new(1)),
            },
            push_receiver,
        ))
    }

    pub async fn request(&self, opcode: VoiceOpcode, data: Value) -> Result<Value, VoiceRpcError> {
        self.request_with_timeout(opcode, data, REQUEST_TIMEOUT)
            .await
    }

    pub async fn request_with_timeout(
        &self,
        opcode: VoiceOpcode,
        data: Value,
        timeout: Duration,
    ) -> Result<Value, VoiceRpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).to_string();
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(id.clone(), sender);
        let frame = json!({ "id": id, "op": opcode as u8, "data": data });
        if self
            .outgoing
            .send(Message::text(frame.to_string()))
            .is_err()
        {
            self.pending.lock().await.remove(&id);
            return Err(VoiceRpcError::NotConnected);
        }
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_closed)) => Err(VoiceRpcError::Disconnected),
            Err(_elapsed) => {
                self.pending.lock().await.remove(&id);
                Err(VoiceRpcError::TimedOut(opcode))
            }
        }
    }

    pub async fn request_with_retry(
        &self,
        opcode: VoiceOpcode,
        data: Value,
    ) -> Result<Value, VoiceRpcError> {
        let mut attempt = 0;
        loop {
            match self.request(opcode, data.clone()).await {
                Err(error)
                    if attempt < PRODUCE_RETRIES
                        && error.to_string().contains(VOICE_STATE_NOT_FOUND) =>
                {
                    attempt += 1;
                    tokio::time::sleep(RETRY_STEP * attempt).await;
                }
                result => return result,
            }
        }
    }

    pub fn close(&self, code: u16, reason: &str) {
        let _ = self.outgoing.send(Message::Close(Some(CloseFrame {
            code: CloseCode::from(code),
            reason: reason.to_owned().into(),
        })));
    }
}

#[cfg(test)]
mod tests;
