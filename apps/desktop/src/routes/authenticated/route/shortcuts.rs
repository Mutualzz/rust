use super::*;

use crate::components::quick_switcher::{QuickSwitcher, QuickSwitcherEvent};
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
            ShortcutId::ToggleMute | ShortcutId::ToggleDeafen | ShortcutId::DisconnectVoice => {}
        }
    }

    fn go_to_adjacent_unread_channel(
        &mut self,
        direction: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let channel_id = self
            .state
            .read(cx)
            .adjacent_unread_channel(self.selected_channel_id.as_deref(), direction)
            .map(|channel| channel.id.clone());
        if let Some(channel_id) = channel_id {
            self.open_channel_by_id(&channel_id, window, cx);
        }
    }

    fn toggle_quick_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_switcher.take().is_some() {
            cx.notify();
            return;
        }
        if self.blocked_by_lockdown(cx) {
            return;
        }
        let client_state = self.state.clone();
        let switcher = cx.new(|cx| QuickSwitcher::new(client_state, cx));
        let subscription = cx.subscribe_in(
            &switcher,
            window,
            |chat, _switcher, event: &QuickSwitcherEvent, window, cx| {
                let QuickSwitcherEvent::Choose(channel_id) = event;
                chat.quick_switcher = None;
                chat.open_channel_by_id(channel_id, window, cx);
                cx.notify();
            },
        );
        self.quick_switcher = Some((switcher, subscription));
        cx.notify();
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
