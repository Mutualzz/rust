use gpui::{AnyElement, Context, Entity, div, prelude::*, px};
use mutualzz_client::discovery::{
    DISCOVERY_PITCH_MAX_LENGTH, SpaceDiscoveryState, pitch_can_submit,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::rest_message;
use mutualzz_client::staff::{DATE_FORMAT, format_staff_date};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::explore::discovery_requirement_list::discovery_requirement_list;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::staff::{muted_text, spawn_staff_request};
use crate::components::toast;
use crate::stores::query_client;

const PITCH_ROWS: usize = 4;
const CONTENT_MAX_WIDTH: f32 = 640.0;

pub(super) fn pitch_input(cx: &mut Context<SpaceSettingsModal>) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(PITCH_ROWS, None)
            .with_max_length(DISCOVERY_PITCH_MAX_LENGTH)
            .with_placeholder(t("space:discovery.placeholder"))
    })
}

impl SpaceSettingsModal {
    fn discovery_key(&self) -> QueryKey {
        QueryKey::new(["space-discovery".to_owned(), self.space_id.clone()])
    }

    pub(super) fn ensure_discovery(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure_finished(
            &self.discovery_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.space_discovery(&space_id).await }
            },
            |state, _cx| state,
            cx,
        );
    }

    fn store_discovery(&self, state: SpaceDiscoveryState, cx: &mut Context<Self>) {
        query_client::set_data(&self.discovery_key(), state, QueryOptions::default(), cx);
    }

    fn apply_discovery(&mut self, cx: &mut Context<Self>) {
        if self.discovery_applying {
            return;
        }
        let pitch = self.discovery_pitch.read(cx).text().trim().to_owned();
        self.discovery_applying = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        spawn_staff_request(
            async move { rest.apply_space_discovery(&space_id, &pitch).await },
            |modal: &mut Self, result, cx| {
                modal.discovery_applying = false;
                match result {
                    Ok(state) => {
                        modal.store_discovery(state, cx);
                        modal
                            .discovery_pitch
                            .update(cx, |input, cx| input.clear_content(cx));
                        modal.discovery_error = None;
                        toast::show_success(t("space:discovery.submitted"), cx);
                    }
                    Err(error) => {
                        let message = rest_message(&error);
                        modal.discovery_error = Some(if message.is_empty() {
                            t("space:profile.genericError")
                        } else {
                            message
                        });
                    }
                }
            },
            cx,
        );
    }

    fn withdraw_discovery(&mut self, cx: &mut Context<Self>) {
        if self.discovery_withdrawing {
            return;
        }
        self.discovery_withdrawing = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        spawn_staff_request(
            async move { rest.withdraw_space_discovery(&space_id).await },
            |modal: &mut Self, result, cx| {
                modal.discovery_withdrawing = false;
                match result {
                    Ok(state) => modal.store_discovery(state, cx),
                    Err(error) => {
                        let message = rest_message(&error);
                        toast::show_error(
                            if message.is_empty() {
                                t("space:profile.genericError")
                            } else {
                                message
                            },
                            cx,
                        );
                    }
                }
            },
            cx,
        );
    }

    fn discovery_notice(
        &self,
        state: &SpaceDiscoveryState,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let message = match state.status()? {
            "rejected" => match state.can_reapply_at.as_deref() {
                Some(date) => t_args(
                    "space:discovery.rejectedUntil",
                    &[("date", &format_staff_date(date, DATE_FORMAT))],
                ),
                None => t("space:discovery.rejected"),
            },
            "delisted" => t("space:discovery.delisted"),
            _ => return None,
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(div().typography(TypographyLevel::BodySm).child(message))
                .children(state.staff_response().map(|response| {
                    muted_text(
                        t_args("space:discovery.response", &[("text", &response)]),
                        cx,
                    )
                }))
                .into_any_element(),
        )
    }

    fn discovery_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let can_submit = pitch_can_submit(self.discovery_pitch.read(cx).text());
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(Textarea::new(
                "space-discovery-pitch",
                &self.discovery_pitch,
                TextareaProps {
                    disabled: self.discovery_applying,
                    ..TextareaProps::default()
                },
            ))
            .children(self.discovery_error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .child(
                div().flex().flex_row().justify_end().child(
                    Button::new(
                        "space-discovery-submit",
                        t("space:discovery.submit"),
                        ButtonProps {
                            disabled: self.discovery_applying || !can_submit,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.apply_discovery(cx))),
                ),
            )
            .into_any_element()
    }

    pub(super) fn discovery_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let key = self.discovery_key();
        let Some(state) = query_client::data::<SpaceDiscoveryState>(&key, cx).cloned() else {
            let error = query_client::state(&key, cx).error;
            return match error {
                Some(error) => div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().colors.danger)
                    .child(error)
                    .into_any_element(),
                None => div().into_any_element(),
            };
        };
        let is_pending = state.is_pending();
        let is_listed = state.is_listed();
        let notice = self.discovery_notice(&state, cx);
        let withdraw = (is_pending || is_listed).then(|| {
            div().flex().child(
                Button::new(
                    "space-discovery-withdraw",
                    if is_listed {
                        t("space:discovery.unlist")
                    } else {
                        t("space:discovery.withdraw")
                    },
                    ButtonProps {
                        color: Color::Danger.into(),
                        variant: Variant::Soft,
                        disabled: self.discovery_withdrawing,
                        ..ButtonProps::default()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| modal.withdraw_discovery(cx))),
            )
        });
        let requirements = (!is_pending && !is_listed).then(|| {
            settings_card(cx)
                .children(card_heading(
                    Some(t("space:discovery.requirementsTitle").into()),
                    Some(t("space:discovery.requirementsDescription").into()),
                    cx,
                ))
                .child(discovery_requirement_list(&state.requirements, cx))
        });
        let form = state.can_apply.then(|| {
            let form = self.discovery_form(cx);
            settings_card(cx)
                .children(card_heading(
                    Some(t("space:discovery.applyTitle").into()),
                    Some(t("space:discovery.applyDescription").into()),
                    cx,
                ))
                .child(form)
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                settings_card(cx)
                    .children(card_heading(
                        Some(t("space:discovery.title").into()),
                        Some(t(state.description_key()).into()),
                        cx,
                    ))
                    .children(notice)
                    .children(withdraw),
            )
            .children(requirements)
            .children(form)
            .into_any_element()
    }
}
