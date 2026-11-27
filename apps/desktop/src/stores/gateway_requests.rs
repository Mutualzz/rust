use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{App, AsyncApp, FutureExt, Global, Task};
use mutualzz_client::GatewayCommand;
use mutualzz_protocol::Opcode;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const NO_RESPONSE: &str = "No response from the server";

pub type ProgressListener = Rc<dyn Fn(&Value, &mut App)>;

#[derive(Default)]
pub struct GatewayRequests {
    pending: HashMap<String, oneshot::Sender<Value>>,
    progress_listeners: HashMap<String, ProgressListener>,
    commands: Option<UnboundedSender<GatewayCommand>>,
}

impl Global for GatewayRequests {}

pub fn init(cx: &mut App) {
    cx.set_global(GatewayRequests::default());
}

pub fn set_commands(commands: UnboundedSender<GatewayCommand>, cx: &mut App) {
    cx.global_mut::<GatewayRequests>().commands = Some(commands);
}

pub fn send(command: GatewayCommand, cx: &App) {
    if let Some(commands) = cx.global::<GatewayRequests>().commands.as_ref() {
        let _ = commands.send(command);
    }
}

pub fn request(opcode: Opcode, fields: Value, cx: &mut App) -> Task<Result<Value, String>> {
    let nonce = mutualzz_client::generate_snowflake();
    let receiver = register(&nonce, cx);
    let sent = cx
        .global::<GatewayRequests>()
        .commands
        .as_ref()
        .is_some_and(|commands| {
            commands
                .send(GatewayCommand::Request {
                    opcode,
                    nonce: nonce.clone(),
                    fields,
                })
                .is_ok()
        });
    if !sent {
        forget(&nonce, cx);
        return Task::ready(Err(NO_RESPONSE.to_owned()));
    }
    cx.spawn(async move |cx| await_ack(nonce, receiver, REQUEST_TIMEOUT, cx).await)
}

pub fn register(nonce: &str, cx: &mut App) -> oneshot::Receiver<Value> {
    let (sender, receiver) = oneshot::channel();
    cx.global_mut::<GatewayRequests>()
        .pending
        .insert(nonce.to_owned(), sender);
    receiver
}

pub fn forget(nonce: &str, cx: &mut App) {
    cx.global_mut::<GatewayRequests>().pending.remove(nonce);
}

pub fn resolve(data: &Value, cx: &mut App) {
    let Some(nonce) = data.get("nonce").and_then(Value::as_str) else {
        return;
    };
    if let Some(sender) = cx.global_mut::<GatewayRequests>().pending.remove(nonce) {
        let _ = sender.send(data.clone());
    }
}

pub fn listen_progress(nonce: &str, listener: ProgressListener, cx: &mut App) {
    cx.global_mut::<GatewayRequests>()
        .progress_listeners
        .insert(nonce.to_owned(), listener);
}

pub fn stop_listening(nonce: &str, cx: &mut App) {
    cx.global_mut::<GatewayRequests>()
        .progress_listeners
        .remove(nonce);
}

pub fn progress(data: &Value, cx: &mut App) {
    let Some(nonce) = data.get("nonce").and_then(Value::as_str) else {
        return;
    };
    let listener = cx
        .global::<GatewayRequests>()
        .progress_listeners
        .get(nonce)
        .cloned();
    if let Some(listener) = listener {
        listener(data, cx);
    }
}

pub async fn await_ack(
    nonce: String,
    receiver: oneshot::Receiver<Value>,
    timeout: Duration,
    cx: &mut AsyncApp,
) -> Result<Value, String> {
    let executor = cx.background_executor().clone();
    let outcome = receiver.with_timeout(timeout, &executor).await;
    let ack = match outcome {
        Ok(Ok(ack)) => ack,
        _ => {
            cx.update(|cx| {
                cx.global_mut::<GatewayRequests>().pending.remove(&nonce);
            });
            return Err(NO_RESPONSE.to_owned());
        }
    };
    if ack.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(ack)
    } else {
        Err(ack
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }
}
