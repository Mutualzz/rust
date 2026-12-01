use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};

use zbus::zvariant::Value;

use crate::main_process::session_bus::{APP_ID, session_bus};

const INTERFACE: &str = "com.canonical.Unity.LauncherEntry";
const PATH: &str = "/com/canonical/unity/launcherentry/mutualzz";

pub fn launcher_update(count: u32) -> (String, HashMap<&'static str, Value<'static>>) {
    (
        format!("application://{APP_ID}.desktop"),
        HashMap::from([
            ("count", Value::I64(i64::from(count))),
            ("count-visible", Value::Bool(count != 0)),
        ]),
    )
}

pub fn set_count(count: u32) {
    static UPDATES: OnceLock<Option<Sender<u32>>> = OnceLock::new();
    let updates = UPDATES.get_or_init(|| {
        let (updates, receiver) = channel();
        std::thread::Builder::new()
            .name("launcher-badge".to_owned())
            .spawn(move || {
                while let Ok(count) = receiver.recv() {
                    let Some(bus) = session_bus() else {
                        return;
                    };
                    let body = launcher_update(count);
                    if let Err(error) =
                        bus.emit_signal(None::<&str>, PATH, INTERFACE, "Update", &body)
                    {
                        eprintln!("failed to set the launcher badge: {error}");
                    }
                }
            })
            .ok()
            .map(|_thread| updates)
    });
    if let Some(updates) = updates {
        let _ = updates.send(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_shows_only_when_there_are_mentions() {
        let (uri, shown) = launcher_update(3);
        assert_eq!(uri, "application://mutualzz.desktop");
        assert_eq!(shown["count"], Value::I64(3));
        assert_eq!(shown["count-visible"], Value::Bool(true));
        assert_eq!(launcher_update(0).1["count-visible"], Value::Bool(false));
    }
}
