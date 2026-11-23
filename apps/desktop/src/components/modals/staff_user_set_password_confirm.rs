use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{InputState, InputType, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;
use std::rc::Rc;

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    notify_on_edit, optional_reason, reason_input, reason_textarea, staff_modal_body,
    staff_modal_card, staff_modal_field, staff_modal_title,
};
use crate::components::staff::{StaffDone, spawn_staff_request};
use crate::components::toast;

pub struct StaffUserSetPasswordConfirm {
    rest: RestClient,
    user_id: String,
    username: String,
    password: Entity<InputState>,
    confirm_password: Entity<InputState>,
    reason: Entity<InputState>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_success: StaffDone,
    _subscriptions: Vec<Subscription>,
}

impl StaffUserSetPasswordConfirm {
    pub fn new(
        rest: RestClient,
        user_id: String,
        username: String,
        on_close: ModalCloseHandler,
        on_success: StaffDone,
        cx: &mut Context<Self>,
    ) -> Self {
        let password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        let confirm_password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        let (reason, reason_subscription) =
            reason_input(t("staff:user.modals.placeholderAudit"), cx);
        let subscriptions = vec![
            notify_on_edit(&password, cx),
            notify_on_edit(&confirm_password, cx),
            reason_subscription,
        ];
        Self {
            rest,
            user_id,
            username,
            password,
            confirm_password,
            reason,
            pending: false,
            on_close,
            on_success,
            _subscriptions: subscriptions,
        }
    }

    fn passwords_match(&self, cx: &Context<Self>) -> bool {
        let password = self.password.read(cx).text();
        !password.is_empty() && password == self.confirm_password.read(cx).text()
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        let password = self.password.read(cx).text().to_owned();
        let reason = optional_reason(&self.reason, cx);
        self.pending = true;
        cx.notify();
        spawn_staff_request(
            async move {
                rest.staff_set_password(&user_id, &password, reason.as_deref())
                    .await
            },
            |modal: &mut Self, result, cx| {
                modal.pending = false;
                match result {
                    Ok(()) => {
                        toast::show_success(
                            t_args(
                                "staff:user.modals.setPassword.success",
                                &[("username", &modal.username)],
                            ),
                            cx,
                        );
                        (modal.on_success)(cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserSetPasswordConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let passwords_match = self.passwords_match(cx);
        let submit = cx.weak_entity();
        let field = |id: &'static str, label_key: &str| InputWithLabelProps {
            id: id.into(),
            label: t(label_key).into(),
            description: None,
            required: false,
            api_error: None,
            disabled: false,
            end_decorator: None,
        };
        Modal::new(
            "staff-user-set-password-modal",
            self.on_close.clone(),
            staff_modal_card(5.0, window, cx)
                .child(staff_modal_title(t("staff:user.modals.setPassword.title")))
                .child(staff_modal_body(t_args(
                    "staff:user.modals.setPassword.body",
                    &[("username", &self.username)],
                )))
                .child(input_with_label(
                    field(
                        "staff-user-new-password",
                        "staff:user.modals.setPassword.newPassword",
                    ),
                    &self.password,
                    window,
                    cx,
                ))
                .child(input_with_label(
                    field(
                        "staff-user-confirm-password",
                        "staff:user.modals.setPassword.confirmPassword",
                    ),
                    &self.confirm_password,
                    window,
                    cx,
                ))
                .child(staff_modal_field(
                    t("staff:user.modals.reasonOptional"),
                    1.25,
                    reason_textarea("staff-user-set-password-reason", &self.reason),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-user-set-password",
                        confirm_label: t("staff:user.modals.setPassword.submit").into(),
                        confirm_color: Color::Danger,
                        pending: self.pending,
                        confirm_disabled: self.pending || !passwords_match,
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
