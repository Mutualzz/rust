use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{InputState, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;
use std::rc::Rc;

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    optional_reason, reason_input, reason_textarea, staff_modal_body, staff_modal_card,
    staff_modal_field, staff_modal_title,
};
use crate::components::staff::{StaffUserUpdated, spawn_staff_request};
use crate::components::toast;

pub struct StaffUserDisableConfirm {
    rest: RestClient,
    user_id: String,
    username: String,
    disable: bool,
    reason: Entity<InputState>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_success: StaffUserUpdated,
    _subscription: Subscription,
}

impl StaffUserDisableConfirm {
    pub fn new(
        rest: RestClient,
        user_id: String,
        username: String,
        disable: bool,
        on_close: ModalCloseHandler,
        on_success: StaffUserUpdated,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reason, subscription) = reason_input(
            if disable {
                t("staff:user.modals.disable.placeholder")
            } else {
                t("staff:user.modals.placeholderAudit")
            },
            cx,
        );
        Self {
            rest,
            user_id,
            username,
            disable,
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
        let disable = self.disable;
        let reason = optional_reason(&self.reason, cx);
        self.pending = true;
        cx.notify();
        spawn_staff_request(
            async move {
                rest.staff_set_disabled(&user_id, disable, reason.as_deref())
                    .await
            },
            |modal: &mut Self, result, cx| {
                modal.pending = false;
                match result {
                    Ok(user) => (modal.on_success)(user, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserDisableConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.disable {
            t("staff:user.modals.disable.title")
        } else {
            t("staff:user.modals.disable.enableTitle")
        };
        let body = t_args(
            if self.disable {
                "staff:user.modals.disable.bodyDisable"
            } else {
                "staff:user.modals.disable.bodyEnable"
            },
            &[("username", &self.username)],
        );
        let reason_empty = optional_reason(&self.reason, cx).is_none();
        let submit = cx.weak_entity();
        Modal::new(
            "staff-user-disable-modal",
            self.on_close.clone(),
            staff_modal_card(4.75, window, cx)
                .child(staff_modal_title(title.clone()))
                .child(staff_modal_body(body))
                .child(staff_modal_field(
                    if self.disable {
                        t("staff:user.modals.reasonRequired")
                    } else {
                        t("staff:user.modals.reasonOptional")
                    },
                    1.25,
                    reason_textarea("staff-user-disable-reason", &self.reason),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-user-disable",
                        confirm_label: title.into(),
                        confirm_color: Color::Danger,
                        pending: self.pending,
                        confirm_disabled: self.pending || (self.disable && reason_empty),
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
