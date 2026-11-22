use gpui::{App, Global};
use tokio::sync::watch;

struct PresenceRefresh {
    sender: watch::Sender<u64>,
}

impl Global for PresenceRefresh {}

pub fn init(cx: &mut App) {
    let (sender, _receiver) = watch::channel(0);
    cx.set_global(PresenceRefresh { sender });
}

pub fn request(cx: &App) {
    if let Some(refresh) = cx.try_global::<PresenceRefresh>() {
        refresh.sender.send_modify(|generation| *generation += 1);
    }
}

pub fn subscribe(cx: &App) -> Option<watch::Receiver<u64>> {
    cx.try_global::<PresenceRefresh>()
        .map(|refresh| refresh.sender.subscribe())
}
