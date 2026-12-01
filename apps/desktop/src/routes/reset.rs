use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, SharedString, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::rest_message;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputType, StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Responsive, Size, SizeValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use crate::components::button;
use crate::components::onboarding::language_select::language_select;
use crate::components::onboarding::onboarding_frame::{OnboardingFrameProps, onboarding_frame};
use crate::components::onboarding::onboarding_heading::onboarding_heading;

const CARD_WIDTH: f32 = 480.0;
const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.125,
    sm: Some(0.25),
    md: Some(0.5),
    lg: None,
    xl: None,
};
const INPUT_SIZE: Responsive<SizeValue> = Responsive {
    xs: SizeValue::Size(Size::Md),
    sm: Some(SizeValue::Size(Size::Lg)),
    md: None,
    lg: None,
    xl: None,
};

pub struct PasswordChanged;

pub struct ResetView {
    api_url: String,
    token: String,
    signed_in: bool,
    password: Entity<InputState>,
    confirm_password: Entity<InputState>,
    error: Option<SharedString>,
    is_pending: bool,
}

impl EventEmitter<PasswordChanged> for ResetView {}

impl ResetView {
    pub fn new(
        api_url: String,
        token: String,
        signed_in: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        let confirm_password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        window.focus(&password.focus_handle(cx), cx);
        Self {
            api_url,
            token,
            signed_in,
            password,
            confirm_password,
            error: None,
            is_pending: false,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.is_pending {
            return;
        }
        let api_url = self.api_url.clone();
        let token = self.token.clone();
        let password = self.password.read(cx).text().to_owned();
        let confirm_password = self.confirm_password.read(cx).text().to_owned();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::reset_password(&api_url, &token, &password, &confirm_password)
                .await
        });
        self.is_pending = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.is_pending = false;
                match result {
                    Ok(()) => cx.emit(PasswordChanged),
                    Err(error) => view.error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ResetView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let danger = cx.theme().colors.danger;
        let input_size = INPUT_SIZE.resolve(breakpoint);
        let label_level = if breakpoint == Breakpoint::Xs {
            TypographyLevel::BodySm
        } else {
            TypographyLevel::BodyMd
        };
        let field = |id: &'static str, label: String, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(theme_spacing(FIELD_GAP.resolve(breakpoint)))
                .child(
                    div()
                        .typography(label_level)
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .child(Input::new(
                    id,
                    input,
                    InputProps {
                        full_width: true,
                        size: input_size,
                        ..InputProps::default()
                    },
                ))
        };
        let error = self.error.clone().map(|error| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(danger)
                .child(error)
        });
        let content: AnyElement = div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .gap(theme_spacing(6.0))
            .child(onboarding_heading(t("auth:reset.title"), None, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(4.0))
                    .child(
                        field(
                            "reset-password",
                            t("auth:reset.newPassword"),
                            &self.password,
                        )
                        .children(error),
                    )
                    .child(field(
                        "reset-confirm-password",
                        t("auth:reset.confirmNewPassword"),
                        &self.confirm_password,
                    )),
            )
            .child(
                Button::new(
                    "reset-submit",
                    t("auth:actions.changePassword"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        full_width: true,
                        disabled: self.is_pending,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(|view, _event, _window, cx| view.submit(cx))),
            )
            .into_any_element();
        let footer = language_select(cx);
        onboarding_frame(
            OnboardingFrameProps {
                header: None,
                footer: Some(footer),
                width: CARD_WIDTH,
                scrollable: true,
                signed_in: self.signed_in,
            },
            content,
            window,
            cx,
        )
    }
}
