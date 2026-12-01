use chrono::Utc;
use gpui::{AnyElement, Context, Entity, div, prelude::*};
use mutualzz_client::space_flags::can_space_use_vanity;
use mutualzz_client::staff::{
    DATE_FORMAT, PARTNER_PITCH_MAX_LENGTH, PARTNER_PITCH_MIN_LENGTH, SpaceVanityInfo,
    format_staff_date,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::staff::muted_text;
use crate::components::staff::staff_requests::spawn_staff_gateway;
use crate::components::toast;
use crate::stores::query_client;

const PITCH_ROWS: usize = 4;

pub(super) fn pitch_input(cx: &mut Context<SpaceSettingsModal>) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(PITCH_ROWS, None)
            .with_max_length(PARTNER_PITCH_MAX_LENGTH)
            .with_placeholder(t("space:partner.placeholder"))
    })
}

impl SpaceSettingsModal {
    fn submit_application(&mut self, cx: &mut Context<Self>) {
        if self.submitting_application {
            return;
        }
        let pitch = self.partner_pitch.read(cx).text().trim().to_owned();
        self.submitting_application = true;
        cx.notify();
        spawn_staff_gateway::<Self, serde_json::Value, _>(
            Opcode::PartnerApplicationSubmit,
            serde_json::json!({ "spaceId": self.space_id, "pitch": pitch }),
            "space:profile.genericError",
            |modal, result, cx| {
                modal.submitting_application = false;
                match result {
                    Ok(_response) => {
                        modal
                            .partner_pitch
                            .update(cx, |input, cx| input.clear_content(cx));
                        modal.partner_error = None;
                        toast::show_success(t("space:partner.submitted"), cx);
                        query_client::invalidate(&["space-vanity-info", &modal.space_id], cx);
                    }
                    Err(message) => modal.partner_error = Some(message),
                }
            },
            cx,
        );
    }

    fn partner_rejection(
        &self,
        info: &SpaceVanityInfo,
        can_apply: bool,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let application = info
            .application
            .as_ref()
            .filter(|application| application.is_rejected())?;
        let message = match info.can_reapply_at.as_deref().filter(|_| !can_apply) {
            Some(date) => t_args(
                "space:partner.rejectedUntil",
                &[("date", &format_staff_date(date, DATE_FORMAT))],
            ),
            None => t("space:partner.rejected"),
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(div().typography(TypographyLevel::BodySm).child(message))
                .children(application.staff_response.clone().map(|response| {
                    muted_text(t_args("space:partner.response", &[("text", &response)]), cx)
                }))
                .into_any_element(),
        )
    }

    fn application_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let pitch_length = self.partner_pitch.read(cx).text().trim().chars().count();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(Textarea::new(
                "space-partner-pitch",
                &self.partner_pitch,
                TextareaProps {
                    disabled: self.submitting_application,
                    ..TextareaProps::default()
                },
            ))
            .children(self.partner_error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .child(
                div().flex().flex_row().justify_end().child(
                    Button::new(
                        "space-partner-submit",
                        t("space:partner.submit"),
                        ButtonProps {
                            disabled: self.submitting_application
                                || pitch_length < PARTNER_PITCH_MIN_LENGTH,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(|modal, _event, _window, cx| modal.submit_application(cx)),
                    ),
                ),
            )
            .into_any_element()
    }

    pub(super) fn partner_card(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let can_use_vanity = self
            .space(cx)
            .is_some_and(|space| can_space_use_vanity(space.flag_bits()));
        if can_use_vanity {
            return Some(
                settings_card(cx)
                    .children(card_heading(
                        Some(t("space:nav.pages.partner").into()),
                        Some(t("space:partner.active").into()),
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        let info = query_client::data::<SpaceVanityInfo>(&self.vanity_info_key(), cx).cloned()?;
        let can_apply = info.can_apply(Utc::now());
        let pending = info
            .application
            .as_ref()
            .is_some_and(|application| application.is_pending());
        let rejection = self.partner_rejection(&info, can_apply, cx);
        let form = can_apply.then(|| self.application_form(cx));
        Some(
            settings_card(cx)
                .children(card_heading(
                    Some(t("space:partner.title").into()),
                    Some(
                        if pending {
                            t("space:partner.pending")
                        } else {
                            t("space:partner.description")
                        }
                        .into(),
                    ),
                    cx,
                ))
                .children(rejection)
                .children(form)
                .into_any_element(),
        )
    }
}
