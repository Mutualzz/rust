use std::rc::Rc;

use gpui::{App, Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*};
use mutualzz_client::staff::{StaffSpace, StaffSpaceResponse, VANITY_MAX_LENGTH};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, InputStateEvent, Modal, ModalCloseHandler,
    StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::modals::modal_form::{ModalActionsProps, modal_actions};
use crate::components::modals::staff_user_modal::{
    limited_reason_input, reason_textarea, staff_modal_body, staff_modal_card, staff_modal_field,
    staff_modal_title, trimmed_text,
};
use crate::components::space::vanity_url_prefix::vanity_url_prefix;
use crate::components::staff::sections::space_flags::StaffSpaceUpdated;
use crate::components::staff::staff_requests::spawn_staff_gateway;
use crate::components::toast;

const REASON_MAX_LENGTH: usize = 400;

pub struct StaffSpaceVanityModal {
    space_id: String,
    space_name: String,
    current_code: String,
    code: Entity<InputState>,
    reason: Entity<InputState>,
    error: Option<String>,
    pending: bool,
    on_close: ModalCloseHandler,
    on_updated: StaffSpaceUpdated,
    _subscriptions: [Subscription; 2],
}

impl StaffSpaceVanityModal {
    pub fn new(
        space: &StaffSpace,
        on_close: ModalCloseHandler,
        on_updated: StaffSpaceUpdated,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let current_code = space.space.vanity_code.clone().unwrap_or_default();
        let code = cx.new(|cx| InputState::new(cx).with_max_length(VANITY_MAX_LENGTH));
        code.update(cx, |input, cx| {
            input.set_content(current_code.clone(), window, cx)
        });
        let (reason, reason_subscription) = limited_reason_input(
            t("staff:space.modals.reasonPlaceholder"),
            REASON_MAX_LENGTH,
            cx,
        );
        let code_subscription =
            cx.subscribe(&code, |modal, _input, event: &InputStateEvent, cx| {
                if *event == InputStateEvent::Edited {
                    modal.error = None;
                }
                cx.notify();
            });
        Self {
            space_id: space.space.id.clone(),
            space_name: space.space.name.clone(),
            current_code,
            code,
            reason,
            error: None,
            pending: false,
            on_close,
            on_updated,
            _subscriptions: [reason_subscription, code_subscription],
        }
    }

    fn normalized_code(&self, cx: &App) -> String {
        trimmed_text(&self.code, cx).to_lowercase()
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let code = Some(self.normalized_code(cx)).filter(|code| !code.is_empty());
        let reason = trimmed_text(&self.reason, cx);
        self.pending = true;
        cx.notify();
        spawn_staff_gateway::<Self, StaffSpaceResponse, _>(
            Opcode::StaffSpaceVanitySet,
            serde_json::json!({
                "spaceId": self.space_id,
                "vanityCode": code,
                "reason": reason,
            }),
            "staff:spaces.updateError",
            |modal, result, cx| {
                modal.pending = false;
                match result {
                    Ok(response) => {
                        toast::show_success(t("space:vanity.updated"), cx);
                        (modal.on_updated)(response.space, cx);
                    }
                    Err(message) => modal.error = Some(message),
                }
            },
            cx,
        );
    }
}

impl Render for StaffSpaceVanityModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().colors.danger;
        let code = self.normalized_code(cx);
        let changed = code != self.current_code;
        let removing = changed && code.is_empty();
        let reason_empty = trimmed_text(&self.reason, cx).is_empty();
        let submit = cx.weak_entity();
        let code_field = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                Input::new(
                    "staff-space-vanity-code",
                    &self.code,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .start_decorator(vanity_url_prefix(cx)),
            )
            .children(self.error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }));
        Modal::new(
            "staff-space-vanity-modal",
            self.on_close.clone(),
            staff_modal_card(4.75, window, cx)
                .child(staff_modal_title(t("staff:space.actions.changeVanity")))
                .child(staff_modal_body(t_args(
                    "staff:space.modals.vanityBody",
                    &[("name", &self.space_name)],
                )))
                .child(staff_modal_field(t("space:vanity.title"), 1.25, code_field))
                .child(staff_modal_field(
                    t("staff:user.modals.reasonRequired"),
                    1.25,
                    reason_textarea("staff-space-vanity-reason", &self.reason),
                ))
                .child(modal_actions(
                    ModalActionsProps {
                        id: "staff-space-vanity",
                        confirm_label: if removing {
                            t("space:vanity.remove").into()
                        } else {
                            t("space:vanity.save").into()
                        },
                        confirm_color: if removing {
                            Color::Danger
                        } else {
                            Color::Primary
                        },
                        pending: self.pending,
                        confirm_disabled: self.pending || !changed || reason_empty,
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
