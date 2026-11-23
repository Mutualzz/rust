use gpui::{Context, Entity, IntoElement, Render, SharedString, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::staff::{DEFAULT_RESTRICT_HOURS, RESTRICT_DURATIONS};
use mutualzz_i18n::t;
use mutualzz_ui::{InputState, Modal, ModalCloseHandler, Select, SelectOption, SelectProps};
use mutualzz_ui_core::Color;
use std::rc::Rc;

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    optional_reason, reason_input, reason_textarea, staff_modal_body, staff_modal_card,
    staff_modal_field, staff_modal_title, trimmed_text,
};
use crate::components::staff::{StaffUserUpdated, spawn_staff_request};
use crate::components::toast;

pub struct StaffUserRestrictConfirm {
    rest: RestClient,
    user_id: String,
    hours: u32,
    reason: Entity<InputState>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_success: StaffUserUpdated,
    _subscription: Subscription,
}

impl StaffUserRestrictConfirm {
    pub fn new(
        rest: RestClient,
        user_id: String,
        on_close: ModalCloseHandler,
        on_success: StaffUserUpdated,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reason, subscription) = reason_input(t("staff:user.modals.restrict.placeholder"), cx);
        Self {
            rest,
            user_id,
            hours: DEFAULT_RESTRICT_HOURS,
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
        let hours = self.hours;
        let reason = trimmed_text(&self.reason, cx);
        self.pending = true;
        cx.notify();
        spawn_staff_request(
            async move { rest.staff_restrict(&user_id, hours, &reason).await },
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

impl Render for StaffUserRestrictConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reason_empty = optional_reason(&self.reason, cx).is_none();
        let submit = cx.weak_entity();
        let hours_modal = cx.weak_entity();
        let duration = Select::new(
            "staff-user-restrict-duration",
            SelectProps::default(),
            RESTRICT_DURATIONS
                .iter()
                .map(|(hours, label_key)| SelectOption {
                    value: hours.to_string().into(),
                    label: t(label_key).into(),
                    variant: None,
                    content: None,
                })
                .collect(),
            Some(SharedString::from(self.hours.to_string())),
        )
        .on_change(move |value, _window, cx| {
            if let Ok(hours) = value.parse::<u32>() {
                let _ = hours_modal.update(cx, |modal, cx| {
                    modal.hours = hours;
                    cx.notify();
                });
            }
        });
        Modal::new(
            "staff-user-restrict-modal",
            self.on_close.clone(),
            staff_modal_card(5.0, window, cx)
                .child(staff_modal_title(t("staff:user.modals.restrict.title")))
                .child(staff_modal_body(t("staff:user.modals.restrict.body")))
                .child(staff_modal_field(
                    t("staff:user.modals.restrict.duration"),
                    1.25,
                    duration,
                ))
                .child(staff_modal_field(
                    t("staff:user.modals.reasonRequired"),
                    1.25,
                    reason_textarea("staff-user-restrict-reason", &self.reason),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-user-restrict",
                        confirm_label: t("staff:user.modals.restrict.submit").into(),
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
