use tokio::sync::mpsc::UnboundedSender;
use zbus::blocking::{MessageIterator, Proxy};
use zbus::{MatchRule, message};

use crate::main_process::session_bus::system_bus;

const DESTINATION: &str = "org.freedesktop.NetworkManager";
const PATH: &str = "/org/freedesktop/NetworkManager";
const STATE_ASLEEP: u32 = 10;
const STATE_CONNECTED_LOCAL: u32 = 50;

pub fn is_online(state: u32) -> bool {
    !(STATE_ASLEEP..STATE_CONNECTED_LOCAL).contains(&state)
}

fn run(changes: &UnboundedSender<bool>) -> zbus::Result<()> {
    let Some(bus) = system_bus() else {
        return Ok(());
    };
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(DESTINATION)?
        .path(PATH)?
        .interface(DESTINATION)?
        .member("StateChanged")?
        .build();
    let signals = MessageIterator::for_match_rule(rule, &bus, None)?;
    if let Ok(state) =
        Proxy::new(&bus, DESTINATION, PATH, DESTINATION)?.get_property::<u32>("State")
    {
        let _ = changes.send(is_online(state));
    }
    for signal in signals {
        let signal = signal?;
        if let Ok(state) = signal.body().deserialize::<u32>()
            && changes.send(is_online(state)).is_err()
        {
            break;
        }
    }
    Ok(())
}

pub fn watch(changes: UnboundedSender<bool>) {
    let _ = std::thread::Builder::new()
        .name("network-state".to_owned())
        .spawn(move || {
            if let Err(error) = run(&changes) {
                eprintln!("stopped watching the network state: {error}");
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_missing_connection_is_offline() {
        assert!(is_online(0));
        assert!(!is_online(10));
        assert!(!is_online(20));
        assert!(!is_online(40));
        assert!(is_online(50));
        assert!(is_online(70));
    }
}
