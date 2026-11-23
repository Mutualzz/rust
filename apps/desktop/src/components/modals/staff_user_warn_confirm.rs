use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{InputState, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;
use std::rc::Rc;

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    optional_reason, reason_input, reason_textarea, staff_modal_body, staff_modal_card,
    staff_modal_field, staff_modal_title, trimmed_text,
};
use crate::components::staff::{StaffDone, spawn_staff_request};
use crate::components::toast;

pub struct StaffUserWarnConfirm {
    rest: RestClient,
    user_id: String,
    username: String,
    reason: Entity<InputState>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_success: StaffDone,
    _subscription: Subscription,
}

impl StaffUserWarnConfirm {
    pub fn new(
        rest: RestClient,
        user_id: String,
        username: String,
        on_close: ModalCloseHandler,
        on_success: StaffDone,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reason, subscription) = reason_input(t("staff:user.modals.warn.placeholder"), cx);
        Self {
            rest,
            user_id,
            username,
            reason,
            pending: false,
            on_close,
            on_success,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        let reason = trimmed_text(&self.reason, cx);
        self.pending = true;
        cx.notify();
        spawn_staff_request(
            async move { rest.staff_warn(&user_id, &reason).await },
            |modal: &mut Self, result, cx| {
                modal.pending = false;
                match result {
                    Ok(outcome) => {
                        (modal.on_success)(cx);
                        toast::show_success(
                            if outcome.email_sent {
                                t("staff:user.modals.warn.toastSent")
                            } else {
                                t("staff:user.modals.warn.toastEmailFailed")
                            },
                            cx,
                        );
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserWarnConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reason_empty = optional_reason(&self.reason, cx).is_none();
        let submit = cx.weak_entity();
        Modal::new(
            "staff-user-warn-modal",
            self.on_close.clone(),
            staff_modal_card(5.0, window, cx)
                .child(staff_modal_title(t("staff:user.modals.warn.title")))
                .child(staff_modal_body(t_args(
                    "staff:user.modals.warn.body",
                    &[("username", &self.username)],
                )))
                .child(staff_modal_field(
                    t("staff:user.modals.reasonRequired"),
                    1.25,
                    reason_textarea("staff-user-warn-reason", &self.reason),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-user-warn",
                        confirm_label: t("staff:user.modals.warn.submit").into(),
                        confirm_color: Color::Danger,
                        pending: self.pending,
                        confirm_disabled: self.pending || reason_empty,
                    },
                    self.on_close.clone(),
                    Rc::new(move |_window, cx| {
                        let _ = submit.update(cx, |modal, cx| modal.submit(cx));
                    }),
                )),
        )
        .show_close_button(false)
    }
}
