use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::mpsc::UnboundedSender;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::Value;
use zbus::{MatchRule, message};

use super::{DesktopNotification, NotificationClick};
use crate::main_process::session_bus::{APP_ID, session_bus};

const APP_NAME: &str = "Mutualzz";
const DESTINATION: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const DEFAULT_ACTION: &str = "default";
const DEFAULT_ACTION_LABEL: &str = "View";
const URGENCY_NORMAL: u8 = 1;
const EXPIRES_DEFAULT: i32 = -1;

struct Request {
    notification: DesktopNotification,
    clicks: UnboundedSender<NotificationClick>,
}

struct Shown {
    click: NotificationClick,
    clicks: UnboundedSender<NotificationClick>,
}

#[derive(Default)]
struct ShownNotifications {
    by_id: HashMap<u32, Shown>,
    tokens: HashMap<u32, String>,
}

impl ShownNotifications {
    fn activation_token(&mut self, id: u32, token: String) {
        if self.by_id.contains_key(&id) {
            self.tokens.insert(id, token);
        }
    }

    fn action(&mut self, id: u32, action: &str) {
        if action != DEFAULT_ACTION {
            return;
        }
        let Some(shown) = self.by_id.remove(&id) else {
            return;
        };
        let click = NotificationClick {
            activation_token: self.tokens.remove(&id),
            ..shown.click
        };
        let _ = shown.clicks.send(click);
    }

    fn closed(&mut self, id: u32) {
        self.by_id.remove(&id);
        self.tokens.remove(&id);
    }
}

fn listen(bus: &Connection, shown: &Mutex<ShownNotifications>) -> zbus::Result<()> {
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(DESTINATION)?
        .path(PATH)?
        .interface(DESTINATION)?
        .build();
    for message in MessageIterator::for_match_rule(rule, bus, None)? {
        let message = message?;
        let header = message.header();
        let Some(member) = header.member() else {
            continue;
        };
        let body = message.body();
        let Ok(mut shown) = shown.lock() else {
            continue;
        };
        match member.as_str() {
            "ActivationToken" => {
                if let Ok((id, token)) = body.deserialize::<(u32, String)>() {
                    shown.activation_token(id, token);
                }
            }
            "ActionInvoked" => {
                if let Ok((id, action)) = body.deserialize::<(u32, String)>() {
                    shown.action(id, &action);
                }
            }
            "NotificationClosed" => {
                if let Ok((id, _reason)) = body.deserialize::<(u32, u32)>() {
                    shown.closed(id);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn notify(
    proxy: &Proxy<'_>,
    capabilities: &[String],
    notification: &DesktopNotification,
) -> zbus::Result<u32> {
    let has = |name: &str| capabilities.iter().any(|capability| capability == name);
    let actions: Vec<&str> = if has("actions") {
        vec![DEFAULT_ACTION, DEFAULT_ACTION_LABEL]
    } else {
        Vec::new()
    };
    let mut hints: HashMap<&str, Value<'_>> = HashMap::from([
        ("urgency", Value::U8(URGENCY_NORMAL)),
        ("desktop-entry", Value::from(APP_ID)),
        ("sender-pid", Value::I64(i64::from(std::process::id()))),
    ]);
    for append in ["append", "x-canonical-append"] {
        if has(append) {
            hints.insert(append, Value::from("true"));
            break;
        }
    }
    proxy.call(
        "Notify",
        &(
            APP_NAME,
            0_u32,
            "",
            notification.title.as_str(),
            notification.body.as_str(),
            actions,
            hints,
            EXPIRES_DEFAULT,
        ),
    )
}

fn run(requests: &Receiver<Request>) -> zbus::Result<()> {
    let Some(bus) = session_bus() else {
        return Ok(());
    };
    let shown = Arc::new(Mutex::new(ShownNotifications::default()));
    let listener_bus = bus.clone();
    let listener_shown = shown.clone();
    let _ = std::thread::Builder::new()
        .name("notification-clicks".to_owned())
        .spawn(move || {
            if let Err(error) = listen(&listener_bus, &listener_shown) {
                eprintln!("stopped listening for notification clicks: {error}");
            }
        });
    let proxy = Proxy::new(&bus, DESTINATION, PATH, DESTINATION)?;
    let capabilities: Vec<String> = proxy.call("GetCapabilities", &()).unwrap_or_default();
    while let Ok(request) = requests.recv() {
        match notify(&proxy, &capabilities, &request.notification) {
            Ok(id) => {
                if let Ok(mut shown) = shown.lock() {
                    shown.by_id.insert(
                        id,
                        Shown {
                            click: NotificationClick {
                                channel_id: request.notification.channel_id,
                                message_id: request.notification.message_id,
                                activation_token: None,
                            },
                            clicks: request.clicks,
                        },
                    );
                }
            }
            Err(error) => eprintln!("failed to show desktop notification: {error}"),
        }
    }
    Ok(())
}

pub fn show(notification: DesktopNotification, clicks: UnboundedSender<NotificationClick>) {
    static REQUESTS: OnceLock<Option<Sender<Request>>> = OnceLock::new();
    let requests = REQUESTS.get_or_init(|| {
        let (requests, receiver) = channel();
        std::thread::Builder::new()
            .name("notifications".to_owned())
            .spawn(move || {
                if let Err(error) = run(&receiver) {
                    eprintln!("desktop notifications stopped: {error}");
                }
            })
            .ok()
            .map(|_thread| requests)
    });
    if let Some(requests) = requests {
        let _ = requests.send(Request {
            notification,
            clicks,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_with(
        id: u32,
    ) -> (
        ShownNotifications,
        tokio::sync::mpsc::UnboundedReceiver<NotificationClick>,
    ) {
        let (clicks, receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut shown = ShownNotifications::default();
        shown.by_id.insert(
            id,
            Shown {
                click: NotificationClick {
                    channel_id: Some("channel".to_owned()),
                    message_id: Some("message".to_owned()),
                    activation_token: None,
                },
                clicks,
            },
        );
        (shown, receiver)
    }

    #[test]
    fn a_click_opens_its_channel_with_the_activation_token() {
        let (mut shown, mut receiver) = shown_with(4);
        shown.activation_token(4, "token".to_owned());
        shown.action(4, "default");
        let click = receiver.try_recv().expect("click");
        assert_eq!(click.channel_id.as_deref(), Some("channel"));
        assert_eq!(click.message_id.as_deref(), Some("message"));
        assert_eq!(click.activation_token.as_deref(), Some("token"));
        shown.action(4, "default");
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn other_notifications_and_closed_ones_are_ignored() {
        let (mut shown, mut receiver) = shown_with(4);
        shown.activation_token(9, "token".to_owned());
        assert!(shown.tokens.is_empty());
        shown.action(9, "default");
        shown.action(4, "other");
        assert!(receiver.try_recv().is_err());
        shown.closed(4);
        shown.action(4, "default");
        assert!(receiver.try_recv().is_err());
    }
}
