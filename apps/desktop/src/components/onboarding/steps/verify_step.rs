use std::time::Duration;

use gpui::{App, Context, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::rest_message;
use mutualzz_client::staff::has_user_flag;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, Variant, theme_spacing};

use super::StepSave;
use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::onboarding::{CODE_LENGTH, OnboardingView, StepContent};

const RESEND_COOLDOWN_SECONDS: u32 = 60;
const ONE_SECOND: Duration = Duration::from_secs(1);

impl OnboardingView {
    fn is_verified(&self, cx: &App) -> bool {
        self.client_state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|user| has_user_flag(user, "Verified"))
    }

    fn code_digits(&self, cx: &App) -> String {
        self.code
            .read(cx)
            .text()
            .chars()
            .filter(char::is_ascii_digit)
            .collect()
    }

    pub(crate) fn can_verify(&self, cx: &App) -> bool {
        self.is_verified(cx) || (!self.editing_email && self.code_digits(cx).len() == CODE_LENGTH)
    }

    pub(crate) fn save_verify(&self, cx: &mut Context<Self>) -> Option<StepSave> {
        if self.is_verified(cx) {
            return None;
        }
        let rest = self.rest.clone();
        let code = self.code_digits(cx);
        let request = Tokio::spawn_result(cx, async move { rest.verify_email(&code).await });
        Some(cx.spawn(async move |_view, _cx| {
            request.await.map_err(|error| rest_message(&error).into())
        }))
    }

    fn start_cooldown(&mut self, cx: &mut Context<Self>) {
        self.cooldown = RESEND_COOLDOWN_SECONDS;
        self.cooldown_task = cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(ONE_SECOND).await;
                let remaining = view.update(cx, |view, cx| {
                    view.cooldown = view.cooldown.saturating_sub(1);
                    cx.notify();
                    view.cooldown
                });
                if !matches!(remaining, Ok(seconds) if seconds > 0) {
                    return;
                }
            }
        });
    }

    fn send_code(&mut self, cx: &mut Context<Self>) {
        if self.sending_code || self.cooldown > 0 {
            return;
        }
        self.sending_code = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.send_email_code().await });
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.sending_code = false;
                match result {
                    Ok(()) => {
                        view.error = None;
                        view.start_cooldown(cx);
                    }
                    Err(error) => view.error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn change_email(&mut self, cx: &mut Context<Self>) {
        let email = self.new_email.read(cx).text().trim().to_owned();
        if email.is_empty() || self.changing_email {
            return;
        }
        self.changing_email = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.change_email_unverified(&email).await },
        );
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.changing_email = false;
                match result {
                    Ok(()) => {
                        view.error = None;
                        view.editing_email = false;
                        view.cooldown = 0;
                        view.cooldown_task = gpui::Task::ready(());
                    }
                    Err(error) => view.error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn verify_step(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        let email = self
            .account(cx)
            .and_then(|account| account.email)
            .unwrap_or_default();
        let description = t_args(
            "settings:onboarding.steps.verify.description",
            &[("email", &email)],
        );
        let can_save = self.can_verify(cx);
        let content = if self.is_verified(cx) {
            let success = cx.theme().colors.success;
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(success)
                .child(t("settings:onboarding.steps.verify.done"))
                .into_any_element()
        } else if self.editing_email {
            self.email_fields(window, cx)
        } else {
            self.code_fields(window, cx)
        };
        StepContent {
            description: Some(description),
            content: Some(content),
            can_save,
        }
    }

    fn email_fields(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let empty = self.new_email.read(cx).text().trim().is_empty();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(input_with_label(
                InputWithLabelProps {
                    id: "onboarding-email".into(),
                    label: t("settings:account.newEmail").into(),
                    description: None,
                    required: false,
                    api_error: self.error.clone(),
                    disabled: false,
                    end_decorator: None,
                },
                &self.new_email,
                window,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(2.0))
                    .child(
                        Button::new(
                            "onboarding-change-email",
                            t("settings:account.changeEmail"),
                            ButtonProps {
                                variant: Variant::Soft,
                                loading: self.changing_email,
                                disabled: self.changing_email || empty,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(|view, _event, _window, cx| view.change_email(cx))),
                    )
                    .child(
                        Button::new(
                            "onboarding-cancel-email",
                            t("common:cancel"),
                            ButtonProps {
                                variant: Variant::Plain,
                                disabled: self.changing_email,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |view, _event, _window, cx| {
                                view.error = None;
                                view.editing_email = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    fn code_fields(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let info = cx.theme().colors.info;
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(input_with_label(
                InputWithLabelProps {
                    id: "onboarding-code".into(),
                    label: t("settings:account.verificationCode").into(),
                    description: None,
                    required: false,
                    api_error: self.error.clone(),
                    disabled: false,
                    end_decorator: None,
                },
                &self.code,
                window,
                cx,
            ))
            .child(
                Button::new(
                    "onboarding-send-code",
                    if self.cooldown > 0 {
                        t_args(
                            "settings:onboarding.steps.verify.sendAgain",
                            &[("seconds", &self.cooldown)],
                        )
                    } else {
                        t("settings:account.sendVerificationCode")
                    },
                    ButtonProps {
                        variant: Variant::Soft,
                        full_width: true,
                        loading: self.sending_code,
                        disabled: self.sending_code || self.cooldown > 0,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(|view, _event, _window, cx| view.send_code(cx))),
            )
            .child(
                div()
                    .id("onboarding-wrong-email")
                    .mr_auto()
                    .cursor_pointer()
                    .typography(TypographyLevel::BodySm)
                    .text_color(info)
                    .on_click(cx.listener(|view, _event, window, cx| {
                        view.error = None;
                        view.editing_email = true;
                        view.new_email
                            .update(cx, |input, cx| input.set_content("", window, cx));
                        cx.notify();
                    }))
                    .child(t("settings:onboarding.steps.verify.wrongEmail")),
            )
            .into_any_element()
    }
}
