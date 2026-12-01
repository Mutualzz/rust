use gpui::{App, Global};

#[cfg(not(any(windows, target_os = "macos")))]
mod network_manager;

struct NetworkState {
    online: bool,
}

impl Global for NetworkState {}

pub fn is_online(cx: &App) -> bool {
    cx.try_global::<NetworkState>()
        .is_none_or(|state| state.online)
}

#[cfg(windows)]
fn current_online() -> bool {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|profile| profile.GetNetworkConnectivityLevel())
        .is_ok_and(|level| level != NetworkConnectivityLevel::None)
}

#[cfg(not(windows))]
fn current_online() -> bool {
    true
}

fn set_online(online: bool, cx: &mut App) {
    let state = cx.global_mut::<NetworkState>();
    if state.online != online {
        state.online = online;
        cx.refresh_windows();
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(NetworkState {
        online: current_online(),
    });
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        network_manager::watch(sender);
        cx.spawn(async move |cx| {
            while let Some(online) = receiver.recv().await {
                cx.update(|cx| set_online(online, cx));
            }
        })
        .detach();
    }
    #[cfg(target_os = "macos")]
    {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        crate::main_process::macos::watch_online(move |online| {
            let _ = sender.send(online);
        });
        cx.spawn(async move |cx| {
            while let Some(online) = receiver.recv().await {
                cx.update(|cx| set_online(online, cx));
            }
        })
        .detach();
    }
    #[cfg(windows)]
    {
        use tokio::sync::mpsc::unbounded_channel;
        use windows::Networking::Connectivity::{
            NetworkInformation, NetworkStatusChangedEventHandler,
        };

        let (sender, mut receiver) = unbounded_channel();
        let handler = NetworkStatusChangedEventHandler::new(move |_sender| {
            let _ = sender.send(current_online());
            Ok(())
        });
        if NetworkInformation::NetworkStatusChanged(&handler).is_err() {
            return;
        }
        cx.spawn(async move |cx| {
            while let Some(online) = receiver.recv().await {
                cx.update(|cx| set_online(online, cx));
            }
        })
        .detach();
    }
}
