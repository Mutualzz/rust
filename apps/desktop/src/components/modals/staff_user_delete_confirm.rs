use gpui::{Context, Entity, IntoElement, Render, SharedString, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::staff::{DeleteMode, DeleteOutcome, confirm_username_matches};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    Input, InputProps, InputState, Modal, ModalCloseHandler, Select, SelectOption, SelectProps,
};
use mutualzz_ui_core::Color;
use std::rc::Rc;

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    notify_on_edit, optional_reason, reason_input, reason_textarea, staff_modal_body,
    staff_modal_card, staff_modal_field, staff_modal_title, trimmed_text,
};
use crate::components::staff::{StaffDone, StaffUserUpdated, spawn_staff_request};
use crate::components::toast;

const SOFT_VALUE: &str = "soft";
const HARD_VALUE: &str = "hard";

pub struct StaffUserDeleteConfirmProps {
    pub rest: RestClient,
    pub user_id: String,
    pub username: String,
    pub is_founder: bool,
    pub allow_hard_delete_only: bool,
    pub on_close: ModalCloseHandler,
    pub on_soft_deleted: StaffUserUpdated,
    pub on_hard_deleted: StaffDone,
}

pub struct StaffUserDeleteConfirm {
    props: StaffUserDeleteConfirmProps,
    mode: DeleteMode,
    reason: Entity<InputState>,
    confirm_username: Entity<InputState>,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl StaffUserDeleteConfirm {
    pub fn new(props: StaffUserDeleteConfirmProps, cx: &mut Context<Self>) -> Self {
        let mode = if props.allow_hard_delete_only {
            DeleteMode::Hard
        } else {
            DeleteMode::Soft
        };
        let (reason, reason_subscription) = reason_input(placeholder(mode), cx);
        let username = props.username.clone();
        let confirm_username = cx.new(|cx| InputState::new(cx).with_placeholder(username));
        let confirm_subscription = notify_on_edit(&confirm_username, cx);
        Self {
            props,
            mode,
            reason,
            confirm_username,
            pending: false,
            _subscriptions: vec![reason_subscription, confirm_subscription],
        }
    }

    fn set_mode(&mut self, mode: DeleteMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.reason.update(cx, |input, cx| {
            input.set_placeholder(Some(placeholder(mode).into()), cx)
        });
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let rest = self.props.rest.clone();
        let user_id = self.props.user_id.clone();
        let mode = self.mode;
        let reason = trimmed_text(&self.reason, cx);
        let confirm_username = trimmed_text(&self.confirm_username, cx).to_lowercase();
        self.pending = true;
        cx.notify();
        spawn_staff_request(
            async move {
                rest.staff_delete_user(&user_id, mode, &reason, &confirm_username)
                    .await
            },
            |modal: &mut Self, result, cx| {
                modal.pending = false;
                match result {
                    Ok(DeleteOutcome::Hard { hard: true }) => (modal.props.on_hard_deleted)(cx),
                    Ok(DeleteOutcome::Hard { hard: false }) => {}
                    Ok(DeleteOutcome::Soft(user)) => (modal.props.on_soft_deleted)(*user, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

fn placeholder(mode: DeleteMode) -> String {
    match mode {
        DeleteMode::Hard => t("staff:user.modals.delete.placeholderHard"),
        DeleteMode::Soft => t("staff:user.modals.delete.placeholderSoft"),
    }
}

impl Render for StaffUserDeleteConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_hard_delete = self.mode == DeleteMode::Hard;
        let title = if is_hard_delete {
            t("staff:user.modals.delete.hardTitle")
        } else {
            t("staff:user.modals.delete.softTitle")
        };
        let username = self.props.username.clone();
        let body = t_args(
            if is_hard_delete {
                "staff:user.modals.delete.hardBody"
            } else {
                "staff:user.modals.delete.softBody"
            },
            &[("username", &username)],
        );
        let reason_empty = optional_reason(&self.reason, cx).is_none();
        let username_matches =
            confirm_username_matches(self.confirm_username.read(cx).text(), &username);
        let show_mode = self.props.is_founder && !self.props.allow_hard_delete_only;
        let mode_modal = cx.weak_entity();
        let submit = cx.weak_entity();
        let mode_select = Select::new(
            "staff-user-delete-mode",
            SelectProps::default(),
            vec![
                SelectOption {
                    value: SharedString::new_static(SOFT_VALUE),
                    label: t("staff:user.modals.delete.softOption").into(),
                    variant: None,
                    content: None,
                },
                SelectOption {
                    value: SharedString::new_static(HARD_VALUE),
                    label: t("staff:user.modals.delete.hardOption").into(),
                    variant: None,
                    content: None,
                },
            ],
            Some(SharedString::new_static(self.mode.as_str())),
        )
        .on_change(move |value, _window, cx| {
            let mode = if value.as_ref() == HARD_VALUE {
                DeleteMode::Hard
            } else {
                DeleteMode::Soft
            };
            let _ = mode_modal.update(cx, |modal, cx| modal.set_mode(mode, cx));
        });
        Modal::new(
            "staff-user-delete-modal",
            self.props.on_close.clone(),
            staff_modal_card(4.75, window, cx)
                .child(staff_modal_title(title.clone()))
                .child(staff_modal_body(body))
                .when(show_mode, |card| {
                    card.child(staff_modal_field(
                        t("staff:user.modals.delete.type"),
                        1.0,
                        mode_select,
                    ))
                })
                .child(staff_modal_field(
                    t("staff:user.modals.reasonRequired"),
                    1.25,
                    reason_textarea("staff-user-delete-reason", &self.reason),
                ))
                .child(staff_modal_field(
                    t_args(
                        "staff:user.modals.delete.confirmUsername",
                        &[("username", &username)],
                    ),
                    1.25,
                    Input::new(
                        "staff-user-delete-confirm-username",
                        &self.confirm_username,
                        InputProps::default(),
                    ),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-user-delete",
                        confirm_label: title.into(),
                        confirm_color: Color::Danger,
                        pending: self.pending,
                        confirm_disabled: self.pending || reason_empty || !username_matches,
                    },
                    self.props.on_close.clone(),
                    Rc::new(move |_window, cx| {
                        let _ = submit.update(cx, |modal, cx| modal.submit(cx));
                    }),
                )),
        )
        .show_close_button(false)
    }
}
