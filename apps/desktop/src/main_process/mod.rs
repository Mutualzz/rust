#[cfg(not(any(windows, target_os = "macos")))]
pub mod app_menu_entry;
pub mod autostart;
pub mod badge;
pub mod crash;
#[cfg(not(any(windows, target_os = "macos")))]
mod desktop_entry;
pub mod global_push_to_talk;
pub mod global_shortcuts;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod media;
#[cfg(windows)]
mod native_icon;
pub mod overlay;
pub mod process_cache;
pub mod protocols;
#[cfg(windows)]
mod registry;
pub mod rpc;
pub mod runtime;
#[cfg(not(any(windows, target_os = "macos")))]
pub mod session_bus;
pub mod spellcheck;
pub mod tray;
pub mod updater;
pub mod windows;

use std::io::{BufRead, BufReader, Write};

use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

const INSTANCE_SOCKET: &str = if cfg!(debug_assertions) {
    "mutualzz-desktop-dev.sock"
} else {
    "mutualzz-desktop.sock"
};

pub struct SecondInstance {
    pub deep_link: Option<String>,
}

pub enum InstanceLock {
    Primary(UnboundedReceiver<SecondInstance>),
    Secondary,
}

fn announce_to_primary(deep_link: Option<&str>) -> bool {
    let Ok(name) = INSTANCE_SOCKET.to_ns_name::<GenericNamespaced>() else {
        return false;
    };
    let Ok(mut stream) = Stream::connect(name) else {
        return false;
    };
    let line = format!("{}\n", deep_link.unwrap_or_default());
    stream.write_all(line.as_bytes()).is_ok()
}

fn serve(sender: UnboundedSender<SecondInstance>) -> bool {
    let Ok(name) = INSTANCE_SOCKET.to_ns_name::<GenericNamespaced>() else {
        return false;
    };
    let listener = match ListenerOptions::new().name(name).create_sync() {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("failed to start the single-instance listener: {error}");
            return false;
        }
    };
    std::thread::spawn(move || {
        for connection in listener.incoming().filter_map(Result::ok) {
            let mut line = String::new();
            if BufReader::new(connection).read_line(&mut line).is_err() {
                continue;
            }
            let link = line.trim();
            let message = SecondInstance {
                deep_link: (!link.is_empty()).then(|| link.to_owned()),
            };
            if sender.send(message).is_err() {
                break;
            }
        }
    });
    true
}

pub fn request_single_instance_lock(deep_link: Option<&str>) -> InstanceLock {
    if announce_to_primary(deep_link) {
        return InstanceLock::Secondary;
    }
    let (sender, receiver) = unbounded_channel();
    serve(sender);
    InstanceLock::Primary(receiver)
}
