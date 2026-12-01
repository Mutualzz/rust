use std::rc::Rc;

use gpui::{App, Context, Entity, IntoElement, Render, Subscription, Window, prelude::*};
use mutualzz_client::staff::{StaffSpace, StaffSpaceResponse};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{Input, InputProps, InputState, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    limited_reason_input, notify_on_edit, reason_textarea, staff_modal_body, staff_modal_card,
    staff_modal_field, staff_modal_title, trimmed_text,
};
use crate::components::staff::staff_requests::spawn_staff_gateway;
use crate::components::toast;

const REASON_MAX_LENGTH: usize = 512;
const ERROR_KEY: &str = "staff:spaces.updateError";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffSpaceActionMode {
    Lockdown,
    Lift,
    Delete,
}

impl StaffSpaceActionMode {
    pub fn title_key(self) -> &'static str {
        match self {
            StaffSpaceActionMode::Lockdown => "staff:report.actions.lockDownSpace",
            StaffSpaceActionMode::Lift => "staff:space.actions.liftLockdown",
            StaffSpaceActionMode::Delete => "staff:report.actions.shutDownSpace",
        }
    }

    fn body_key(self) -> &'static str {
        match self {
            StaffSpaceActionMode::Lockdown => "staff:space.modals.lockdownBody",
            StaffSpaceActionMode::Lift => "staff:space.modals.liftBody",
            StaffSpaceActionMode::Delete => "staff:space.modals.deleteBody",
        }
    }

    fn success_key(self) -> &'static str {
        match self {
            StaffSpaceActionMode::Lockdown => "staff:report.toasts.lockdownSuccess",
            StaffSpaceActionMode::Lift => "staff:space.toasts.lockdownLifted",
            StaffSpaceActionMode::Delete => "staff:space.toasts.deleted",
        }
    }

    fn color(self) -> Color {
        match self {
            StaffSpaceActionMode::Lockdown => Color::Warning,
            StaffSpaceActionMode::Lift => Color::Success,
            StaffSpaceActionMode::Delete => Color::Danger,
        }
    }
}

pub type StaffSpaceActionDone = Rc<dyn Fn(Option<StaffSpace>, &mut App)>;

pub struct StaffSpaceActionConfirm {
    space_id: String,
    space_name: String,
    mode: StaffSpaceActionMode,
    reason: Entity<InputState>,
    confirm_name: Entity<InputState>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_done: StaffSpaceActionDone,
    _subscriptions: [Subscription; 2],
}

impl StaffSpaceActionConfirm {
    pub fn new(
        space_id: String,
        space_name: String,
        mode: StaffSpaceActionMode,
        on_close: ModalCloseHandler,
        on_done: StaffSpaceActionDone,
        cx: &mut Context<Self>,
    ) -> Self {
        let (reason, reason_subscription) = limited_reason_input(
            t("staff:space.modals.reasonPlaceholder"),
            REASON_MAX_LENGTH,
            cx,
        );
        let confirm_name = cx.new(InputState::new);
        let confirm_subscription = notify_on_edit(&confirm_name, cx);
        Self {
            space_id,
            space_name,
            mode,
            reason,
            confirm_name,
            pending: false,
            on_close,
            on_done,
            _subscriptions: [reason_subscription, confirm_subscription],
        }
    }

    fn finish(&mut self, updated: Result<Option<StaffSpace>, String>, cx: &mut Context<Self>) {
        self.pending = false;
        match updated {
            Ok(updated) => {
                toast::show_success(t(self.mode.success_key()), cx);
                (self.on_done)(updated, cx);
            }
            Err(message) => toast::show_error(message, cx),
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let reason = trimmed_text(&self.reason, cx);
        self.pending = true;
        cx.notify();
        if self.mode == StaffSpaceActionMode::Delete {
            spawn_staff_gateway::<Self, serde_json::Value, _>(
                Opcode::StaffSpaceDelete,
                serde_json::json!({ "spaceId": self.space_id, "reason": reason }),
                ERROR_KEY,
                |modal, result, cx| modal.finish(result.map(|_response| None), cx),
                cx,
            );
            return;
        }
        spawn_staff_gateway::<Self, StaffSpaceResponse, _>(
            Opcode::StaffSpaceLockdownSet,
            serde_json::json!({
                "spaceId": self.space_id,
                "enabled": self.mode == StaffSpaceActionMode::Lockdown,
                "reason": reason,
            }),
            ERROR_KEY,
            |modal, result, cx| modal.finish(result.map(|response| Some(response.space)), cx),
            cx,
        );
    }
}

impl Render for StaffSpaceActionConfirm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let deleting = self.mode == StaffSpaceActionMode::Delete;
        let reason_empty = trimmed_text(&self.reason, cx).is_empty();
        let name_confirmed =
            !deleting || trimmed_text(&self.confirm_name, cx) == self.space_name.trim();
        let submit = cx.weak_entity();
        Modal::new(
            "staff-space-action-modal",
            self.on_close.clone(),
            staff_modal_card(4.75, window, cx)
                .child(staff_modal_title(t(self.mode.title_key())))
                .child(staff_modal_body(t_args(
                    self.mode.body_key(),
                    &[("name", &self.space_name)],
                )))
                .child(staff_modal_field(
                    t("staff:user.modals.reasonRequired"),
                    1.25,
                    reason_textarea("staff-space-action-reason", &self.reason),
                ))
                .when(deleting, |card| {
                    card.child(staff_modal_field(
                        t_args(
                            "staff:space.modals.confirmName",
                            &[("name", &self.space_name)],
                        ),
                        1.25,
                        Input::new(
                            "staff-space-confirm-name",
                            &self.confirm_name,
                            InputProps {
                                full_width: true,
                                ..InputProps::default()
                            },
                        ),
                    ))
                })
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-space-action",
                        confirm_label: t(self.mode.title_key()).into(),
                        confirm_color: self.mode.color(),
                        pending: self.pending,
                        confirm_disabled: self.pending || reason_empty || !name_confirmed,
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
