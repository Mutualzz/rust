use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, KeyBinding,
    SharedString, Task, Window, actions, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::{RestClient, login, rest_message};
use mutualzz_i18n::t;

use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputType, PaperProps,
    StyledTypography, paper,
};
use mutualzz_ui_core::{
    Responsive, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::button;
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
    LoggedIn(String),
    OpenRegister,
}

pub struct LoginView {
    api_url: String,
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
        if let Ok(url) = request.await {
            cx.update(|cx| cx.open_url(&url));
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let identifier_input = cx.new(InputState::new);
        let password_input = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        window.focus(&identifier_input.focus_handle(cx), cx);

        Self {
            api_url,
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
                    Ok(token) => cx.emit(LoginEvent::LoggedIn(token)),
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
        let shadow = cx.theme().shadow(CARD_SHADOW.resolve(breakpoint));
        let label_level = LABEL_LEVEL.resolve(breakpoint);
        let footer_level = FOOTER_LEVEL.resolve(breakpoint);
        let footer_size = FOOTER_FONT_SIZE.resolve(breakpoint);
        let button_size = BUTTON_SIZE.resolve(breakpoint);
        let input_size = INPUT_SIZE.resolve(breakpoint);
        let card_width = (viewport_width * CARD_WIDTH_FRACTION.resolve(breakpoint))
            .min(CARD_MAX_WIDTH.resolve(breakpoint));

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
                                .typography(label_level)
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

        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::focus_next_field))
            .children(forgot_modal)
            .children(toast_host)
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                paper(PaperProps::default(), cx)
                    .flex_col()
                    .items_center()
                    .w(px(card_width))
                    .py(px(CARD_PADDING_BLOCK.resolve(breakpoint)))
                    .px(px(CARD_PADDING_INLINE.resolve(breakpoint)))
                    .rounded(px(CARD_RADIUS.resolve(breakpoint)))
                    .gap(px(CARD_GAP.resolve(breakpoint)))
                    .shadow(shadow)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .gap(theme_spacing(1.5))
                            .child(
                                div()
                                    .typography(TITLE_LEVEL.resolve(breakpoint))
                                    .text_size(px(TITLE_FONT_SIZE.resolve(breakpoint)))
                                    .text_center()
                                    .child(t("auth:login.title")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .gap(theme_spacing(2.5))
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
                                                .when(!forgetting_password, |link| {
                                                    link.cursor_pointer()
                                                })
                                                .on_click(cx.listener(
                                                    |view, _event, _window, cx| {
                                                        view.forgot_password(cx)
                                                    },
                                                ))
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
                                        disabled: self.is_submitting,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    |view, _event, window, cx| {
                                        view.submit(&Submit, window, cx);
                                    },
                                )),
                            )
                            .child(
                                Button::new(
                                    "login-discord",
                                    t("settings:discord.continueWithDiscord"),
                                    ButtonProps {
                                        size: button_size,
                                        variant: Variant::Soft,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    |view, _event, _window, cx| {
                                        open_discord_sign_in(view.api_url.clone(), cx)
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .id("login-register")
                            .flex()
                            .flex_row()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(|_view, _event, _window, cx| {
                                cx.emit(LoginEvent::OpenRegister)
                            }))
                            .typography(footer_level)
                            .text_size(px(footer_size))
                            .child(t("auth:login.noAccount"))
                            .child(
                                div()
                                    .text_color(info)
                                    .underline()
                                    .child(t("auth:actions.register")),
                            ),
                    ),
            )
    }
}

const FORGOT_MODAL_RADIUS: f32 = 12.0;
const FORGOT_DISABLED_OPACITY: f32 = 0.5;
const CARD_WIDTH_FRACTION: Responsive<f32> = Responsive {
    xs: 1.0,
    sm: Some(0.9),
    md: Some(0.7),
    lg: Some(0.5),
    xl: Some(0.4),
};
const CARD_MAX_WIDTH: Responsive<f32> = Responsive {
    xs: f32::MAX,
    sm: Some(500.0),
    md: Some(520.0),
    lg: Some(600.0),
    xl: None,
};
const CARD_PADDING_BLOCK: Responsive<f32> = Responsive {
    xs: 24.0,
    sm: Some(32.0),
    md: Some(40.0),
    lg: None,
    xl: None,
};
const CARD_PADDING_INLINE: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: Some(40.0),
    lg: None,
    xl: None,
};
const CARD_RADIUS: Responsive<f32> = Responsive {
    xs: 12.0,
    sm: Some(20.0),
    md: Some(24.0),
    lg: None,
    xl: None,
};
const CARD_GAP: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(24.0),
    md: Some(32.0),
    lg: None,
    xl: None,
};
const CARD_SHADOW: Responsive<usize> = Responsive {
    xs: 2,
    sm: Some(5),
    md: Some(8),
    lg: None,
    xl: None,
};
const TITLE_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::H5,
    sm: Some(TypographyLevel::H4),
    md: Some(TypographyLevel::H3),
    lg: None,
    xl: None,
};
const TITLE_FONT_SIZE: Responsive<f32> = Responsive {
    xs: 20.0,
    sm: Some(24.0),
    md: Some(28.0),
    lg: None,
    xl: None,
};
const LABEL_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: None,
    lg: None,
    xl: None,
};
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
const FOOTER_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: Some(TypographyLevel::BodyLg),
    lg: None,
    xl: None,
};
const FOOTER_FONT_SIZE: Responsive<f32> = Responsive {
    xs: 15.2,
    sm: Some(17.6),
    md: Some(19.2),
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
