use std::time::Duration;

use gpui::{App, Global, Task};

const CLEAR_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    pub id: u64,
    pub text: String,
}

#[derive(Default)]
pub struct AnnouncerStore {
    current: Option<Announcement>,
    next_id: u64,
    clear_task: Option<Task<()>>,
}

impl Global for AnnouncerStore {}

impl AnnouncerStore {
    fn announce(&mut self, text: String) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        self.next_id += 1;
        self.current = Some(Announcement {
            id: self.next_id,
            text,
        });
        true
    }
}

pub fn announce(text: String, cx: &mut App) {
    if !cx.default_global::<AnnouncerStore>().announce(text) {
        return;
    }
    let clear_task = cx.spawn(async move |cx| {
        cx.background_executor().timer(CLEAR_DELAY).await;
        cx.update(|cx| {
            cx.default_global::<AnnouncerStore>().current = None;
            cx.refresh_windows();
        });
    });
    cx.default_global::<AnnouncerStore>().clear_task = Some(clear_task);
    cx.refresh_windows();
}

pub fn current(cx: &App) -> Option<&Announcement> {
    cx.try_global::<AnnouncerStore>()
        .and_then(|store| store.current.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_text_is_ignored_and_each_announcement_gets_a_new_id() {
        let mut store = AnnouncerStore::default();
        assert!(!store.announce("   ".to_owned()));
        assert_eq!(store.current, None);
        assert!(store.announce("Muted".to_owned()));
        assert!(store.announce("Muted".to_owned()));
        assert_eq!(
            store.current,
            Some(Announcement {
                id: 2,
                text: "Muted".to_owned()
            })
        );
    }
}
