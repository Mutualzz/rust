use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, Subscription, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::auth::{RegisterField, RegisterValues, validate_register};
use mutualzz_client::{rest_error, rest_message};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, InputType,
    StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Responsive, Size, SizeValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use crate::components::dob_input::{DateOfBirthChanged, DateOfBirthSelects};
use crate::components::onboarding::discord_button::{discord_button, or_divider};
use crate::components::onboarding::language_select::language_select;
use crate::components::onboarding::onboarding_frame::{
    DEFAULT_WIDTH, OnboardingFrameProps, onboarding_frame,
};
use crate::components::onboarding::onboarding_heading::onboarding_heading;
use crate::components::onboarding::onboarding_progress::{
    ProgressStep, account_steps, onboarding_progress,
};
use crate::components::toast::ToastHost;
use crate::routes::login::open_discord_sign_in;

pub enum RegisterEvent {
    Registered(String),
    OpenLogin,
}

pub struct RegisterView {
    api_url: String,
    email: Entity<InputState>,
    username: Entity<InputState>,
    global_name: Entity<InputState>,
    password: Entity<InputState>,
    confirm_password: Entity<InputState>,
    date_of_birth: Entity<DateOfBirthSelects>,
    password_visible: bool,
    submitted_once: bool,
    api_errors: Vec<(RegisterField, String)>,
    is_pending: bool,
    toast_host: Option<Entity<ToastHost>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<RegisterEvent> for RegisterView {}

impl RegisterView {
    pub fn new(
        api_url: String,
        toast_host: Option<Entity<ToastHost>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text_input = |cx: &mut Context<Self>| cx.new(InputState::new);
        let email = text_input(cx);
        let username = text_input(cx);
        let global_name = text_input(cx);
        let password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        let confirm_password = cx.new(|cx| InputState::new(cx).with_type(InputType::Password));
        window.focus(&email.focus_handle(cx), cx);
        let mut subscriptions = Vec::new();
        for input in [
            &email,
            &username,
            &global_name,
            &password,
            &confirm_password,
        ] {
            subscriptions.push(
                cx.subscribe(input, |_view, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                }),
            );
        }
        for input in [&password, &confirm_password] {
            subscriptions.push(cx.observe(input, |view, input, cx| {
                let visible = input.read(cx).password_visible();
                if visible == view.password_visible {
                    return;
                }
                view.password_visible = visible;
                for other in [view.password.clone(), view.confirm_password.clone()] {
                    if other.read(cx).password_visible() != visible {
                        other.update(cx, |other, cx| other.toggle_password_visible(cx));
                    }
                }
                cx.notify();
            }));
        }
        let date_of_birth = cx.new(|cx| DateOfBirthSelects::new("register-date-of-birth", cx));
        subscriptions.push(cx.subscribe(
            &date_of_birth,
            |_view, _selects, _event: &DateOfBirthChanged, cx| cx.notify(),
        ));
        Self {
            api_url,
            email,
            username,
            global_name,
            password,
            confirm_password,
            date_of_birth,
            password_visible: false,
            submitted_once: false,
            api_errors: Vec::new(),
            is_pending: false,
            toast_host,
            _subscriptions: subscriptions,
        }
    }

    fn values(&self, cx: &gpui::App) -> RegisterValues {
        let text = |input: &Entity<InputState>| input.read(cx).text().to_owned();
        let global_name = text(&self.global_name);
        RegisterValues {
            email: text(&self.email),
            username: text(&self.username),
            global_name: (!global_name.is_empty()).then_some(global_name),
            password: text(&self.password),
            confirm_password: text(&self.confirm_password),
            date_of_birth: self.date_of_birth.read(cx).value(cx),
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.is_pending {
            return;
        }
        self.submitted_once = true;
        let values = self.values(cx);
        if !validate_register(&values, chrono::Local::now().date_naive()).is_empty() {
            cx.notify();
            return;
        }
        let api_url = self.api_url.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::register(&api_url, &values).await
        });
        self.is_pending = true;
        self.api_errors.clear();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.is_pending = false;
                match result {
                    Ok(token) => cx.emit(RegisterEvent::Registered(token)),
                    Err(error) => {
                        let field_errors = rest_error(&error)
                            .map(|rest_error| rest_error.errors.as_slice())
                            .unwrap_or_default();
                        if field_errors.is_empty() {
                            crate::components::toast::show_error(rest_message(&error), cx);
                        }
                        view.api_errors = field_errors
                            .iter()
                            .filter_map(|field_error| {
                                RegisterField::from_path(&field_error.path)
                                    .map(|field| (field, field_error.message.clone()))
                            })
                            .collect();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn field_messages(
        &self,
        field: RegisterField,
        client_errors: &[(RegisterField, String)],
        cx: &gpui::App,
    ) -> Vec<AnyElement> {
        let danger = cx.theme().colors.danger;
        let message = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(danger)
                .child(text)
                .into_any_element()
        };
        client_errors
            .iter()
            .find(|(error_field, _message)| *error_field == field)
            .map(|(_field, text)| message(text.clone()))
            .into_iter()
            .chain(
                self.api_errors
                    .iter()
                    .find(|(error_field, _message)| *error_field == field)
                    .map(|(_field, text)| message(text.clone())),
            )
            .collect()
    }
}

fn field_label(label: &str, required: bool, cx: &gpui::App) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::MEDIUM)
        .child(format!("{label} "))
        .when(required, |label| {
            label.child(div().text_color(cx.theme().colors.danger).child("*"))
        })
        .into_any_element()
}

impl Render for RegisterView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport_width = f32::from(window.viewport_size().width);
        let breakpoint = breakpoint_for_width(viewport_width);
        let info = cx.theme().colors.info;
        let input_size = INPUT_SIZE.resolve(breakpoint);
        let field_gap = FIELD_GAP.resolve(breakpoint);
        let paired = breakpoint != Breakpoint::Xs;
        let client_errors = if self.submitted_once {
            validate_register(&self.values(cx), chrono::Local::now().date_naive())
        } else {
            Vec::new()
        };
        let input_field = |id: &'static str,
                           label: &str,
                           required: bool,
                           field: RegisterField,
                           input: &Entity<InputState>,
                           view: &Self,
                           cx: &gpui::App| {
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(theme_spacing(field_gap))
                .child(field_label(label, required, cx))
                .child(Input::new(
                    id,
                    input,
                    InputProps {
                        full_width: true,
                        size: input_size,
                        ..InputProps::default()
                    },
                ))
                .children(view.field_messages(field, &client_errors, cx))
                .into_any_element()
        };
        let email = input_field(
            "register-email",
            &t("auth:register.email"),
            true,
            RegisterField::Email,
            &self.email,
            self,
            cx,
        );
        let username = input_field(
            "register-username",
            &t("auth:register.username"),
            true,
            RegisterField::Username,
            &self.username,
            self,
            cx,
        );
        let global_name = input_field(
            "register-display-name",
            &t("auth:register.displayName"),
            false,
            RegisterField::GlobalName,
            &self.global_name,
            self,
            cx,
        );
        let password = input_field(
            "register-password",
            &t("auth:register.password"),
            true,
            RegisterField::Password,
            &self.password,
            self,
            cx,
        );
        let confirm_password = input_field(
            "register-confirm-password",
            &t("auth:register.confirmPassword"),
            true,
            RegisterField::ConfirmPassword,
            &self.confirm_password,
            self,
            cx,
        );
        let date_of_birth = div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(field_gap))
            .child(field_label(&t("auth:register.dateOfBirth"), true, cx))
            .child(self.date_of_birth.clone())
            .children(self.field_messages(RegisterField::DateOfBirth, &client_errors, cx));
        let pair = |first: AnyElement, second: AnyElement| {
            div()
                .flex()
                .w_full()
                .items_start()
                .gap(theme_spacing(4.0))
                .map(|row| {
                    if paired {
                        row.flex_row()
                    } else {
                        row.flex_col()
                    }
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .when(paired, |field| field.flex_1())
                        .when(!paired, |field| field.w_full())
                        .min_w_0()
                        .child(first),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .when(paired, |field| field.flex_1())
                        .when(!paired, |field| field.w_full())
                        .min_w_0()
                        .child(second),
                )
        };
        let names = pair(username, global_name);
        let passwords = pair(password, confirm_password);
        let discord = discord_button(
            "register-discord",
            input_size,
            cx.listener(|view, _event, _window, cx| open_discord_sign_in(view.api_url.clone(), cx)),
        );
        let content = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap(theme_spacing(6.0))
            .child(onboarding_heading(t("auth:register.title"), None, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(4.0))
                    .child(email)
                    .child(names)
                    .child(passwords)
                    .child(date_of_birth)
                    .child(
                        Button::new(
                            "register-submit",
                            if self.is_pending {
                                t("auth:actions.submitting")
                            } else {
                                t("auth:actions.createAccount")
                            },
                            ButtonProps {
                                size: input_size,
                                full_width: true,
                                disabled: self.is_pending,
                                color: mutualzz_ui_core::Color::Success.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|view, _event, _window, cx| view.submit(cx))),
                    )
                    .child(or_divider(cx))
                    .child(discord)
                    .child(crate::components::onboarding::legal_consent::legal_consent(
                        "register", cx,
                    )),
            )
            .child(
                div()
                    .id("register-login")
                    .flex()
                    .flex_row()
                    .justify_center()
                    .gap(theme_spacing(1.0))
                    .cursor_pointer()
                    .typography(TypographyLevel::BodySm)
                    .on_click(
                        cx.listener(|_view, _event, _window, cx| cx.emit(RegisterEvent::OpenLogin)),
                    )
                    .child(t("auth:register.hasAccount"))
                    .child(
                        div()
                            .text_color(info)
                            .underline()
                            .child(t("auth:actions.login")),
                    ),
            )
            .into_any_element();
        let header = onboarding_progress(&account_steps(true), ProgressStep::Account, cx);
        let footer = language_select(cx);
        let frame = onboarding_frame(
            OnboardingFrameProps {
                header: Some(header),
                footer: Some(footer),
                width: DEFAULT_WIDTH,
                scrollable: true,
                signed_in: false,
            },
            content,
            window,
            cx,
        );
        div()
            .id("register-page")
            .size_full()
            .on_key_down(
                cx.listener(|view, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "enter" {
                        view.submit(cx);
                    }
                }),
            )
            .children(self.toast_host.clone())
            .child(frame)
    }
}

const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.5,
    sm: Some(0.75),
    md: Some(1.0),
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
