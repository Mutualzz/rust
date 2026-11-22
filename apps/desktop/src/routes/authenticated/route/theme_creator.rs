use std::rc::Rc;

use gpui::{AnyElement, SharedString};

use super::*;
use crate::components::theme_creator::{ThemeCreatorEvent, ThemeCreatorModal};
use crate::stores::theme_creator_store;

impl ChatView {
    pub(crate) fn show_theme_creator(
        &mut self,
        space_id: Option<String>,
        reset: bool,
        cx: &mut Context<Self>,
    ) {
        theme_creator_store::update(cx, |state| {
            state.space_id = space_id;
            if reset {
                state.reset_to_base_theme();
            }
        });
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| ThemeCreatorModal::new(rest, client_state, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, event: &ThemeCreatorEvent, cx| {
            match event {
                ThemeCreatorEvent::Close => chat.theme_creator = None,
                ThemeCreatorEvent::SelectUserTheme(theme_id) => {
                    chat.set_theme(Some(theme_id.clone()), cx)
                }
                ThemeCreatorEvent::StartPreview => {
                    chat.theme_creator = None;
                    chat.user_settings_open = false;
                    chat.close_space_settings();
                }
            }
            cx.notify();
        });
        self.theme_creator = Some((modal, subscription));
        cx.notify();
    }

    pub(crate) fn stop_theme_preview(&mut self, cx: &mut Context<Self>) {
        theme_creator_store::update(cx, |state| {
            state.stop_preview();
        });
        let space_id = theme_creator_store::read(cx).space_id.clone();
        self.show_theme_creator(space_id, false, cx);
    }

    pub(super) fn theme_creator_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (modal, _subscription) = self.theme_creator.as_ref()?;
        let close = cx.weak_entity();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("theme-creator-modal"),
                Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| {
                        chat.theme_creator = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }
}
