use std::sync::OnceLock;
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{
    self, ExtIdleNotificationV1,
};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

const IDLE_STEP: Duration = Duration::from_secs(5);
const START_TIMEOUT: Duration = Duration::from_secs(2);

type IdleSince = Arc<Mutex<Option<Instant>>>;

struct IdleWatcher {
    idle_since: IdleSince,
}

impl IdleWatcher {
    fn set(&self, idle_since: Option<Instant>) {
        if let Ok(mut current) = self.idle_since.lock() {
            *current = idle_since;
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for IdleWatcher {
    fn event(
        _watcher: &mut Self,
        _registry: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _contents: &GlobalListContents,
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(IdleWatcher: ignore WlSeat);
delegate_noop!(IdleWatcher: ExtIdleNotifierV1);

impl Dispatch<ExtIdleNotificationV1, ()> for IdleWatcher {
    fn event(
        watcher: &mut Self,
        _notification: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _data: &(),
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => {
                watcher.set(Instant::now().checked_sub(IDLE_STEP));
            }
            ext_idle_notification_v1::Event::Resumed => watcher.set(None),
            _ => {}
        }
    }
}

fn watch(idle_since: IdleSince, started: impl FnOnce()) -> Option<()> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<IdleWatcher>(&connection).ok()?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
    let notifier: ExtIdleNotifierV1 = globals.bind(&handle, 1..=1, ()).ok()?;
    let step = u32::try_from(IDLE_STEP.as_millis()).ok()?;
    let _notification = notifier.get_idle_notification(step, &seat, &handle, ());
    let mut watcher = IdleWatcher { idle_since };
    queue.roundtrip(&mut watcher).ok()?;
    started();
    loop {
        queue.blocking_dispatch(&mut watcher).ok()?;
    }
}

fn start() -> Option<IdleSince> {
    let idle_since = IdleSince::default();
    let watched = idle_since.clone();
    let (sender, receiver) = sync_channel(1);
    std::thread::Builder::new()
        .name("idle-watcher".to_owned())
        .spawn(move || {
            let _ = watch(watched.clone(), move || {
                let _ = sender.send(());
            });
            if let Ok(mut current) = watched.lock() {
                *current = None;
            }
        })
        .ok()?;
    receiver.recv_timeout(START_TIMEOUT).ok()?;
    Some(idle_since)
}

pub fn idle_seconds() -> Option<u64> {
    static IDLE_SINCE: OnceLock<Option<IdleSince>> = OnceLock::new();
    let idle_since = IDLE_SINCE.get_or_init(start).as_ref()?;
    let idle_since = *idle_since.lock().ok()?;
    Some(idle_since.map_or(0, |since| since.elapsed().as_secs()))
}
