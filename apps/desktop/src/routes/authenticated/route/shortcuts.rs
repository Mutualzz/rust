use super::*;

use crate::components::quick_switcher::{QuickSwitcher, QuickSwitcherEvent};
use crate::stores::announcer_store;
use mutualzz_client::keyboard_shortcuts::ShortcutId;

impl ChatView {
    pub(crate) fn run_shortcut(
        &mut self,
        id: ShortcutId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match id {
            ShortcutId::QuickSwitcher => self.toggle_quick_switcher(window, cx),
            ShortcutId::ShowShortcuts => {
                if !self.shortcuts_help_open && self.blocked_by_lockdown(cx) {
                    return;
                }
                self.shortcuts_help_open = !self.shortcuts_help_open;
                cx.notify();
            }
            ShortcutId::ToggleMemberList => self.toggle_member_list(cx),
            ShortcutId::OpenSettings => {
                if self.blocked_by_lockdown(cx) {
                    return;
                }
                self.user_settings_open = true;
                cx.notify();
            }
            ShortcutId::NextUnreadChannel => self.go_to_adjacent_unread_channel(1, window, cx),
            ShortcutId::PreviousUnreadChannel => self.go_to_adjacent_unread_channel(-1, window, cx),
            ShortcutId::ToggleMute | ShortcutId::ToggleDeafen | ShortcutId::DisconnectVoice => {
                self.run_voice_shortcut(id, cx)
            }
        }
    }

    pub(crate) fn run_voice_shortcut(&mut self, id: ShortcutId, cx: &mut Context<Self>) {
        match id {
            ShortcutId::ToggleMute => {
                self.toggle_voice_mute(cx);
                self.announce_mute_state(cx);
            }
            ShortcutId::ToggleDeafen => {
                self.toggle_voice_deafen(cx);
                self.announce_deafen_state(cx);
            }
            ShortcutId::DisconnectVoice
                if self.state.read(cx).voice.current_channel_id().is_some() =>
            {
                self.leave_voice(cx);
            }
            _ => {}
        }
    }

    fn go_to_adjacent_unread_channel(
        &mut self,
        direction: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some((channel_id, searchable_name)) = state
            .adjacent_unread_channel(self.selected_channel_id.as_deref(), direction)
            .map(|channel| {
                (
                    channel.id.clone(),
                    state.channel_searchable_name(channel).unwrap_or_default(),
                )
            })
        else {
            announcer_store::announce(t("common:announce.noUnread"), cx);
            return;
        };
        self.open_channel_by_id(&channel_id, window, cx);
        announcer_store::announce(searchable_name, cx);
    }

    fn announce_mute_state(&self, cx: &mut Context<Self>) {
        let voice = &self.state.read(cx).voice;
        if voice.space_mute {
            return;
        }
        let key = if voice.self_mute {
            "common:announce.muted"
        } else {
            "common:announce.unmuted"
        };
        announcer_store::announce(t(key), cx);
    }

    fn announce_deafen_state(&self, cx: &mut Context<Self>) {
        let voice = &self.state.read(cx).voice;
        if voice.space_deaf {
            return;
        }
        let key = if voice.self_deaf {
            "common:announce.deafened"
        } else {
            "common:announce.undeafened"
        };
        announcer_store::announce(t(key), cx);
    }

    pub(super) fn toggle_quick_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_switcher.take().is_some() {
            cx.notify();
            return;
        }
        if self.blocked_by_lockdown(cx) {
            return;
        }
        let client_state = self.state.clone();
        let rest = self.rest.clone();
        let active_channel_id = self.selected_channel_id.clone();
        let active_space_id = match &self.selected_section {
            Section::Space(space_id) => Some(space_id.clone()),
            Section::DirectMessages | Section::SpacesList => None,
        };
        let switcher = cx.new(|cx| {
            QuickSwitcher::new(client_state, rest, active_channel_id, active_space_id, cx)
        });
        let subscription = cx.subscribe_in(
            &switcher,
            window,
            |chat, _switcher, event: &QuickSwitcherEvent, window, cx| {
                chat.quick_switcher = None;
                match event {
                    QuickSwitcherEvent::OpenChannel(channel_id) => {
                        chat.open_channel_by_id(channel_id, window, cx);
                    }
                    QuickSwitcherEvent::OpenDirectMessage(user_id) => {
                        chat.open_quick_switcher_dm(user_id.clone(), window, cx);
                    }
                }
                cx.notify();
            },
        );
        self.quick_switcher = Some((switcher, subscription));
        cx.notify();
    }

    fn open_quick_switcher_dm(
        &mut self,
        user_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.open_direct_message(&user_id).await });
        cx.spawn_in(window, async move |chat, cx| {
            let result = request.await;
            let _ = chat.update_in(cx, |chat, window, cx| match result {
                Ok(channel) => {
                    let channel_id = channel.id.clone();
                    chat.state
                        .update(cx, |state, _cx| state.add_channel(channel));
                    chat.open_channel_by_id(&channel_id, window, cx);
                }
                Err(error) => {
                    let message = error.to_string();
                    let message = if message.is_empty() {
                        t("chat:dm.createFailed")
                    } else {
                        message
                    };
                    chat.toast_host
                        .update(cx, |host, cx| host.show_error(message, cx));
                }
            });
        })
        .detach();
    }

    pub(super) fn shortcut_modals_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((switcher, _subscription)) = self.quick_switcher.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("quick-switcher-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.quick_switcher = None;
                            cx.notify();
                        });
                    }),
                    switcher.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if self.shortcuts_help_open {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("keyboard-shortcuts-help-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.shortcuts_help_open = false;
                            cx.notify();
                        });
                    }),
                    crate::components::keyboard_shortcuts_help::keyboard_shortcuts_help(window, cx),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        elements
    }
}
