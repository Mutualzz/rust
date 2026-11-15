use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use mutualzz_protocol::{GatewayFrame, HelloPayload, IdentifyPayload, Opcode};
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::{Instant, interval_at};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::USER_AGENT;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Writer = SplitSink<Socket, Message>;

#[derive(Debug)]
pub enum GatewayEvent {
    Dispatch {
        name: String,
        sequence: Option<u64>,
        data: serde_json::Value,
    },
    HeartbeatAck,
}

pub async fn run_gateway(
    gateway_url: String,
    token: String,
    events: UnboundedSender<GatewayEvent>,
) -> Result<()> {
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

    let identify = IdentifyPayload { token };
    send_frame(&mut writer, &GatewayFrame::new(Opcode::Identify, identify)?).await?;

    let heartbeat_period = Duration::from_millis(hello.heartbeat_interval);
    let mut heartbeat = interval_at(Instant::now() + heartbeat_period, heartbeat_period);
    let mut last_sequence: Option<u64> = None;

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                send_frame(&mut writer, &GatewayFrame::new(Opcode::Heartbeat, last_sequence)?).await?;
            }
            incoming = reader.next() => {
                let message = incoming.context("gateway connection ended")??;
                let Some(frame) = parse_frame(message)? else {
                    continue;
                };
                if let Some(sequence) = frame.s {
                    last_sequence = Some(sequence);
                }
                let event = match frame.op {
                    Opcode::Dispatch => GatewayEvent::Dispatch {
                        name: frame.t.unwrap_or_default(),
                        sequence: frame.s,
                        data: frame.d.unwrap_or_default(),
                    },
                    Opcode::HeartbeatAck => GatewayEvent::HeartbeatAck,
                    Opcode::InvalidSession => bail!("invalid session"),
                    _ => continue,
                };
                if events.send(event).is_err() {
                    return Ok(());
                }
            }
        }
    }
}

fn parse_frame(message: Message) -> Result<Option<GatewayFrame>> {
    let frame = match message {
        Message::Text(text) => serde_json::from_str(text.as_str())?,
        Message::Binary(bytes) => serde_json::from_slice(&bytes)?,
        Message::Close(close_frame) => bail!("gateway closed the connection: {close_frame:?}"),
        _ => return Ok(None),
    };
    Ok(Some(frame))
}

async fn send_frame(writer: &mut Writer, frame: &GatewayFrame) -> Result<()> {
    let json = serde_json::to_string(frame)?;
    writer.send(Message::Text(json.into())).await?;
    Ok(())
}
