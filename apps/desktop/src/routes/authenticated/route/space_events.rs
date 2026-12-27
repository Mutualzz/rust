use mutualzz_client::space_events::{SPACE_EVENT_STATUS_CANCELED, SpaceEvent};
use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::App;
use mutualzz_ui_core::Color;

use super::*;
use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::space_events::space_event_editor_modal::{
    SpaceEventEditorEvent, SpaceEventEditorModal,
};
use crate::components::space_events::space_events_modal::{
    SpaceEventsModal, SpaceEventsModalEvent,
};
use crate::stores::space_event_queries;

pub fn open_space_events(
    space_id: &str,
    event_id: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    let space_id = space_id.to_owned();
    let event_id = event_id.map(str::to_owned);
    chat.update(cx, |chat, cx| {
        chat.show_space_events(space_id, event_id, window, cx)
    });
}

impl ChatView {
    pub(crate) fn space_events_open_for(&self, space_id: &str, cx: &App) -> bool {
        self.space_events_modal
            .as_ref()
            .is_some_and(|(modal, _subscription)| modal.read(cx).space_id() == space_id)
    }

    pub(crate) fn show_space_events(
        &mut self,
        space_id: String,
        event_id: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((modal, _subscription)) = self.space_events_modal.as_ref()
            && modal.read(cx).space_id() == space_id
        {
            modal.update(cx, |modal, cx| modal.select(event_id, cx));
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal_space_id = space_id.clone();
        let modal =
            cx.new(|cx| SpaceEventsModal::new(rest, client_state, modal_space_id, event_id, cx));
        let subscription = cx.subscribe_in(
            &modal,
            _window,
            move |chat, _modal, event: &SpaceEventsModalEvent, window, cx| match event {
                SpaceEventsModalEvent::Close => {
                    chat.space_events_modal = None;
                    cx.notify();
                }
                SpaceEventsModalEvent::Create => {
                    chat.show_space_event_editor(space_id.clone(), None, window, cx)
                }
                SpaceEventsModalEvent::Edit(event) => chat.show_space_event_editor(
                    space_id.clone(),
                    Some(event.as_ref().clone()),
                    window,
                    cx,
                ),
                SpaceEventsModalEvent::Cancel(event) => {
                    chat.space_event_cancel = Some(event.as_ref().clone());
                    cx.notify();
                }
            },
        );
        self.space_events_modal = Some((modal, subscription));
        cx.notify();
    }

    fn show_space_event_editor(
        &mut self,
        space_id: String,
        event: Option<SpaceEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx
            .new(|cx| SpaceEventEditorModal::new(rest, client_state, space_id, event, window, cx));
        let subscription =
            cx.subscribe(&modal, |chat, _modal, event: &SpaceEventEditorEvent, cx| {
                let SpaceEventEditorEvent::Close = event;
                chat.space_event_editor = None;
                cx.notify();
            });
        self.space_event_editor = Some((modal, subscription));
        cx.notify();
    }

    fn cancel_space_event(&mut self, cx: &mut Context<Self>) {
        let Some(event) = self.space_event_cancel.clone() else {
            return;
        };
        let request = space_event_queries::set_status(
            &self.rest,
            &event.space_id,
            &event.id,
            SPACE_EVENT_STATUS_CANCELED,
            cx,
        );
        cx.spawn(async move |chat, cx| {
            let canceled = request.await;
            let _ = chat.update(cx, |chat, cx| {
                if canceled
                    && chat
                        .space_event_cancel
                        .as_ref()
                        .is_some_and(|open| open.id == event.id)
                {
                    chat.space_event_cancel = None;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn space_event_modals_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((modal, _subscription)) = self.space_events_modal.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("space-events-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_events_modal = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.space_event_editor.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("space-event-editor-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_event_editor = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some(event) = self.space_event_cancel.as_ref() {
            let pending = space_event_queries::is_status_pending(&event.id, cx);
            let close = cx.weak_entity();
            let confirm = cx.weak_entity();
            elements.push(
                confirm_dialog(
                    ConfirmDialogProps {
                        id: "space-event-cancel",
                        title: t("space:events.cancelTitle").into(),
                        body: if event.recurrence.is_some() {
                            t_args("space:events.cancelRepeatingBody", &[("name", &event.name)])
                        } else {
                            t_args("space:events.cancelBody", &[("name", &event.name)])
                        }
                        .into(),
                        confirm_label: t("space:events.cancel").into(),
                        cancel_label: t("space:events.keep").into(),
                        pending,
                        body_opacity: 1.0,
                        confirm_color: Color::Danger,
                        confirm_loading: pending,
                        on_close: Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.space_event_cancel = None;
                                cx.notify();
                            });
                        }),
                        on_confirm: Rc::new(move |_window, cx| {
                            let _ = confirm.update(cx, |chat, cx| chat.cancel_space_event(cx));
                        }),
                    },
                    window,
                    cx,
                )
                .into_any_element(),
            );
        }
        elements
    }
}
