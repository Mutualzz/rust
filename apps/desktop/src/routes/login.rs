use crate::stores::oauth_verifier_store;
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, KeyBinding,
    SharedString, Task, Window, actions, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::{LoginOutcome, RestClient, login, rest_message};
use mutualzz_i18n::t;

use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputType, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Responsive, Size, SizeValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use crate::components::onboarding::discord_button::{discord_button, or_divider};
use crate::components::onboarding::language_select::language_select;
use crate::components::onboarding::onboarding_frame::{OnboardingFrameProps, onboarding_frame};
use crate::components::onboarding::onboarding_heading::onboarding_heading;
use crate::components::space::space_icon::space_icon;
use crate::components::toast::ToastHost;

actions!(login_view, [Submit, FocusNextField]);

const KEY_CONTEXT: &str = "LoginView";

pub fn bind_login_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Submit, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", FocusNextField, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", FocusNextField, Some(KEY_CONTEXT)),
    ]);
}

pub enum LoginEvent {
    LoggedIn(LoginOutcome),
    OpenRegister,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JoiningSpace {
    pub name: String,
    pub icon_url: Option<String>,
}

pub struct LoginView {
    api_url: String,
    joining_space: Option<JoiningSpace>,
    identifier_input: Entity<InputState>,
    password_input: Entity<InputState>,
    error: Option<SharedString>,
    forgot_error: Option<SharedString>,
    forgetting_password: bool,
    forgot_sent: bool,
    is_submitting: bool,
    toast_host: Option<Entity<ToastHost>>,
    _login_task: Option<Task<()>>,
}

impl EventEmitter<LoginEvent> for LoginView {}

pub fn open_discord_sign_in(api_url: String, cx: &mut App) {
    let request = Tokio::spawn_result(cx, async move {
        mutualzz_client::auth::discord_auth_url(&api_url).await
    });
    cx.spawn(async move |cx| {
        if let Ok(start) = request.await {
            cx.update(|cx| oauth_verifier_store::open_sign_in(&start, cx));
        }
    })
    .detach();
}

pub fn auth_toast_host(api_url: &str, cdn_url: &str, cx: &mut App) -> Option<Entity<ToastHost>> {
    let rest = RestClient::new(api_url.to_owned(), cdn_url.to_owned(), "").ok()?;
    let host = cx.new(|_cx| ToastHost::new(rest));
    cx.set_global(crate::components::toast::ActiveToastHost(host.downgrade()));
    Some(host)
}

impl LoginView {
    pub fn new(
        api_url: String,
        toast_host: Option<Entity<ToastHost>>,
        notice: Option<SharedString>,
        joining_space: Option<JoiningSpace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let identifier_input = cx.new(InputState::new);
        let password_input = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        window.focus(&identifier_input.focus_handle(cx), cx);

        Self {
            api_url,
            joining_space,
            identifier_input,
            password_input,
            error: notice,
            forgot_error: None,
            forgetting_password: false,
            forgot_sent: false,
            is_submitting: false,
            toast_host,
            _login_task: None,
        }
    }

    pub fn set_joining_space(
        &mut self,
        joining_space: Option<JoiningSpace>,
        cx: &mut Context<Self>,
    ) {
        self.joining_space = joining_space;
        cx.notify();
    }

    fn forgot_password(&mut self, cx: &mut Context<Self>) {
        if self.forgetting_password {
            return;
        }
        let identifier = self.identifier_input.read(cx).text().to_owned();
        if identifier.is_empty() {
            self.forgot_error = Some(t("auth:forgotPassword.usernameRequired").into());
            cx.notify();
            return;
        }
        let api_url = self.api_url.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::forgot_password(&api_url, &identifier).await
        });
        self.forgetting_password = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.forgetting_password = false;
                match result {
                    Ok(()) => view.forgot_sent = true,
                    Err(error) => view.forgot_error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn forgot_sent_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.forgot_sent {
            return None;
        }
        let close = cx.weak_entity();
        let button_close = cx.weak_entity();
        let card = crate::components::paper::paper(
            PaperProps {
                elevation: crate::components::paper::embossed(5, 1),
                ..crate::components::paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .p(theme_spacing(5.0))
        .rounded(px(FORGOT_MODAL_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(t("auth:forgotPassword.title")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .child(t("auth:forgotPassword.message")),
        )
        .child(
            Button::new(
                "forgot-sent-close",
                t("common:close"),
                ButtonProps {
                    color: mutualzz_ui_core::Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = button_close.update(cx, |view, cx| {
                    view.forgot_sent = false;
                    cx.notify();
                });
            }),
        );
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("forgot-password-success"),
                std::rc::Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |view, cx| {
                        view.forgot_sent = false;
                        cx.notify();
                    });
                }),
                card,
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }

    fn focus_next_field(
        &mut self,
        _: &FocusNextField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let identifier_is_focused = self.identifier_input.focus_handle(cx).is_focused(window);
        let next_input = if identifier_is_focused {
            &self.password_input
        } else {
            &self.identifier_input
        };
        window.focus(&next_input.focus_handle(cx), cx);
    }

    fn submit(&mut self, _: &Submit, _window: &mut Window, cx: &mut Context<Self>) {
        if self.is_submitting {
            return;
        }

        let identifier = self.identifier_input.read(cx).text().trim().to_owned();
        let password = self.password_input.read(cx).text().to_owned();
        if identifier.is_empty() || password.is_empty() {
            self.error = Some(t("auth:login.missingCredentials").into());
            cx.notify();
            return;
        }

        let api_url = self.api_url.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { login(&api_url, &identifier, &password).await },
            );

        self.is_submitting = true;
        self.error = None;
        self._login_task = Some(cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.is_submitting = false;
                match result {
                    Ok(outcome) => cx.emit(LoginEvent::LoggedIn(outcome)),
                    Err(error) => view.error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for LoginView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport_width = f32::from(window.viewport_size().width);
        let breakpoint = breakpoint_for_width(viewport_width);
        let colors = cx.theme().colors;
        let info = colors.info;
        let danger = colors.danger;
        let button_size = BUTTON_SIZE.resolve(breakpoint);
        let input_size = INPUT_SIZE.resolve(breakpoint);

        let field = |label: &str, input: &Entity<InputState>, extra: Option<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap(theme_spacing(FIELD_GAP.resolve(breakpoint)))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!("{label} "))
                                .child(div().text_color(danger).child("*")),
                        )
                        .child(Input::new(
                            SharedString::from(label.to_owned()),
                            input,
                            InputProps {
                                full_width: true,
                                size: input_size,
                                ..InputProps::default()
                            },
                        )),
                )
                .children(extra)
        };

        let forgetting_password = self.forgetting_password;
        let forgot_modal = self.forgot_sent_modal(cx);
        let toast_host = self.toast_host.clone();
        let error = self.error.clone().map(|error| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(danger)
                .child(error)
                .into_any_element()
        });

        let joining_space = self.joining_space.clone().map(|space| {
            let icon = space_icon(
                "login-joining-space-icon",
                &space.name,
                space.icon_url,
                false,
                JOINING_ICON_SIZE,
                cx,
            )
            .into_any_element();
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(theme_spacing(3.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_center()
                        .child(t("auth:login.inviteContext")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(icon)
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_center()
                                .child(space.name),
                        ),
                )
        });

        let discord = discord_button(
            "login-discord",
            button_size,
            cx.listener(|view, _event, _window, cx| open_discord_sign_in(view.api_url.clone(), cx)),
        );
        let content = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap(theme_spacing(6.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(3.0))
                    .child(onboarding_heading(t("auth:login.title"), None, cx))
                    .children(joining_space),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(4.0))
                    .child(field(
                        &t("auth:login.usernameOrEmail"),
                        &self.identifier_input,
                        self.forgot_error.clone().map(|forgot_error| {
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(danger)
                                .child(forgot_error)
                                .into_any_element()
                        }),
                    ))
                    .child(field(
                        &t("auth:login.password"),
                        &self.password_input,
                        Some(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.5))
                                .children(error)
                                .child(
                                    div()
                                        .id("forgot-password")
                                        .mr_auto()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(info)
                                        .when(forgetting_password, |link| {
                                            link.opacity(FORGOT_DISABLED_OPACITY)
                                        })
                                        .when(!forgetting_password, |link| link.cursor_pointer())
                                        .on_click(cx.listener(|view, _event, _window, cx| {
                                            view.forgot_password(cx)
                                        }))
                                        .child(t("auth:login.forgotPassword")),
                                )
                                .into_any_element(),
                        ),
                    ))
                    .child(
                        Button::new(
                            "login-submit",
                            t("auth:actions.login"),
                            ButtonProps {
                                size: button_size,
                                full_width: true,
                                disabled: self.is_submitting,
                                color: mutualzz_ui_core::Color::Success.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            |view, _event, window, cx| {
                                view.submit(&Submit, window, cx);
                            },
                        )),
                    )
                    .child(or_divider(cx))
                    .child(discord),
            )
            .child(
                div()
                    .id("login-register")
                    .flex()
                    .flex_row()
                    .justify_center()
                    .gap(theme_spacing(1.0))
                    .cursor_pointer()
                    .on_click(
                        cx.listener(|_view, _event, _window, cx| cx.emit(LoginEvent::OpenRegister)),
                    )
                    .typography(TypographyLevel::BodySm)
                    .child(t("auth:login.noAccount"))
                    .child(
                        div()
                            .text_color(info)
                            .underline()
                            .child(t("auth:actions.register")),
                    ),
            )
            .into_any_element();
        let footer = language_select(cx);
        let frame = onboarding_frame(
            OnboardingFrameProps {
                header: None,
                footer: Some(footer),
                width: CARD_WIDTH,
                scrollable: true,
                signed_in: false,
            },
            content,
            window,
            cx,
        );
        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::focus_next_field))
            .children(forgot_modal)
            .children(toast_host)
            .size_full()
            .child(frame)
    }
}

const CARD_WIDTH: f32 = 480.0;
const JOINING_ICON_SIZE: f32 = 36.0;
const FORGOT_MODAL_RADIUS: f32 = 12.0;
const FORGOT_DISABLED_OPACITY: f32 = 0.5;
const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.5,
    sm: Some(0.75),
    md: Some(0.875),
    lg: None,
    xl: None,
};
const BUTTON_SIZE: Responsive<SizeValue> = Responsive {
    xs: SizeValue::Size(Size::Md),
    sm: Some(SizeValue::Size(Size::Lg)),
    md: None,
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
