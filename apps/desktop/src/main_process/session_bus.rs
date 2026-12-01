use std::sync::OnceLock;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

pub const APP_ID: &str = "mutualzz";
const METHOD_TIMEOUT: Duration = Duration::from_secs(5);

fn connect(name: &str, builder: zbus::Result<Builder<'static>>) -> Option<Connection> {
    builder
        .and_then(|builder| builder.method_timeout(METHOD_TIMEOUT).build())
        .inspect_err(|error| eprintln!("failed to connect to the {name} bus: {error}"))
        .ok()
}

pub fn session_bus() -> Option<Connection> {
    static CONNECTION: OnceLock<Option<Connection>> = OnceLock::new();
    CONNECTION
        .get_or_init(|| connect("session", Builder::session()))
        .clone()
}

pub fn system_bus() -> Option<Connection> {
    static CONNECTION: OnceLock<Option<Connection>> = OnceLock::new();
    CONNECTION
        .get_or_init(|| connect("system", Builder::system()))
        .clone()
}
