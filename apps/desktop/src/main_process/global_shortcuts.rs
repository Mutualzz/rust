use std::str::FromStr;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui::{App, Global, WeakEntity};
use mutualzz_client::keyboard_shortcuts::{
    GLOBAL_SHORTCUT_IDS, ShortcutId, current_platform, global_accelerator, shortcut_for,
};

use crate::routes::authenticated::ChatView;
use crate::stores::app_store::AppStore;

#[derive(Default)]
pub struct GlobalShortcuts {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<(ShortcutId, HotKey)>,
    bindings: Option<Vec<(ShortcutId, Option<String>)>>,
    failures: Vec<ShortcutId>,
    overlay_hotkey: Option<HotKey>,
    chat: Option<WeakEntity<ChatView>>,
    listening: bool,
}

impl Global for GlobalShortcuts {}

impl GlobalShortcuts {
    fn manager(&mut self) -> Option<&GlobalHotKeyManager> {
        if self.manager.is_none() {
            self.manager = GlobalHotKeyManager::new().ok();
        }
        self.manager.as_ref()
    }

    fn unregister_ours(&mut self) {
        if let Some(manager) = self.manager.as_ref() {
            for (_id, hotkey) in self.registered.drain(..) {
                let _ = manager.unregister(hotkey);
            }
        }
        self.registered.clear();
    }

    fn register(&mut self, id: ShortcutId, accelerator: &str) -> bool {
        let Ok(hotkey) = HotKey::from_str(accelerator) else {
            return false;
        };
        let Some(manager) = self.manager() else {
            return false;
        };
        if manager.register(hotkey).is_err() {
            return false;
        }
        self.registered.push((id, hotkey));
        true
    }

    fn set_global_shortcuts(
        &mut self,
        bindings: &[(ShortcutId, Option<String>)],
    ) -> Vec<ShortcutId> {
        self.unregister_ours();
        let mut failed_ids = Vec::new();
        for (id, accelerator) in bindings {
            let Some(accelerator) = accelerator.as_deref() else {
                continue;
            };
            if !self.register(*id, accelerator) {
                failed_ids.push(*id);
            }
        }
        failed_ids
    }
}

fn wanted_bindings(cx: &App) -> Vec<(ShortcutId, Option<String>)> {
    let store = cx.global::<AppStore>();
    let platform = current_platform();
    GLOBAL_SHORTCUT_IDS
        .iter()
        .map(|id| {
            let accelerator = store
                .voice_shortcuts_work_everywhere
                .then(|| {
                    global_accelerator(&shortcut_for(&store.keyboard_shortcuts, *id), platform)
                })
                .flatten();
            (*id, accelerator)
        })
        .collect()
}

pub fn sync(cx: &mut App) {
    let bindings = wanted_bindings(cx);
    let shortcuts = cx.default_global::<GlobalShortcuts>();
    if shortcuts.bindings.as_ref() == Some(&bindings) {
        return;
    }
    let failures = shortcuts.set_global_shortcuts(&bindings);
    shortcuts.bindings = Some(bindings);
    if shortcuts.failures != failures {
        shortcuts.failures = failures;
        cx.refresh_windows();
    }
}

pub fn failures(cx: &App) -> &[ShortcutId] {
    cx.try_global::<GlobalShortcuts>()
        .map_or(&[], |shortcuts| shortcuts.failures.as_slice())
}

pub fn set_overlay_hotkey(accelerator: Option<&str>, cx: &mut App) -> bool {
    let shortcuts = cx.default_global::<GlobalShortcuts>();
    if let Some(previous) = shortcuts.overlay_hotkey.take()
        && let Some(manager) = shortcuts.manager.as_ref()
    {
        let _ = manager.unregister(previous);
    }
    let Some(hotkey) = accelerator.and_then(|accelerator| HotKey::from_str(accelerator).ok())
    else {
        return accelerator.is_none();
    };
    let Some(manager) = shortcuts.manager() else {
        return false;
    };
    if manager.register(hotkey).is_err() {
        return false;
    }
    shortcuts.overlay_hotkey = Some(hotkey);
    true
}

pub fn is_handled_globally(id: ShortcutId, cx: &App) -> bool {
    cx.global::<AppStore>().voice_shortcuts_work_everywhere && id.is_global()
}

fn dispatch(hotkey_id: u32, cx: &mut App) {
    let shortcuts = cx.default_global::<GlobalShortcuts>();
    if shortcuts
        .overlay_hotkey
        .is_some_and(|hotkey| hotkey.id() == hotkey_id)
    {
        crate::main_process::overlay::toggle_interactive(cx);
        return;
    }
    let Some(id) = shortcuts
        .registered
        .iter()
        .find(|(_id, hotkey)| hotkey.id() == hotkey_id)
        .map(|(id, _hotkey)| *id)
    else {
        return;
    };
    let Some(chat) = shortcuts.chat.clone() else {
        return;
    };
    let _ = chat.update(cx, |chat, cx| chat.run_voice_shortcut(id, cx));
}

pub fn install(chat: WeakEntity<ChatView>, cx: &mut App) {
    let shortcuts = cx.default_global::<GlobalShortcuts>();
    shortcuts.chat = Some(chat);
    if shortcuts.listening {
        return;
    }
    shortcuts.listening = true;
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<GlobalHotKeyEvent>();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        let _ = sender.send(event);
    }));
    cx.spawn(async move |cx| {
        while let Some(event) = receiver.recv().await {
            if event.state() != HotKeyState::Pressed {
                continue;
            }
            cx.update(|cx| dispatch(event.id(), cx));
        }
    })
    .detach();
}
