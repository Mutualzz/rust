use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::auth::{RegisterField, RegisterValues, validate_register};
use mutualzz_client::rest_error;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, InputType,
    PaperProps, Select, SelectOption, SelectProps, StyledTypography, paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, Responsive, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing,
};

use crate::components::button;
use crate::components::toast::ToastHost;
use crate::routes::login::open_discord_sign_in;

const MONTHS: [(&str, &str); 12] = [
    ("01", "auth:dob.months.01"),
    ("02", "auth:dob.months.02"),
    ("03", "auth:dob.months.03"),
    ("04", "auth:dob.months.04"),
    ("05", "auth:dob.months.05"),
    ("06", "auth:dob.months.06"),
    ("07", "auth:dob.months.07"),
    ("08", "auth:dob.months.08"),
    ("09", "auth:dob.months.09"),
    ("10", "auth:dob.months.10"),
    ("11", "auth:dob.months.11"),
    ("12", "auth:dob.months.12"),
];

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
    day: Entity<InputState>,
    year: Entity<InputState>,
    month: Option<SharedString>,
    password_visible: bool,
    submitted_once: bool,
    api_error: Option<(RegisterField, String)>,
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
        let day = cx.new(|cx| {
            InputState::new(cx)
                .with_type(InputType::Number)
                .with_placeholder(t("auth:dob.day"))
        });
        let year = cx.new(|cx| {
            InputState::new(cx)
                .with_type(InputType::Number)
                .with_placeholder(t("auth:dob.year"))
        });
        window.focus(&email.focus_handle(cx), cx);
        let mut subscriptions = Vec::new();
        for input in [
            &email,
            &username,
            &global_name,
            &password,
            &confirm_password,
            &day,
            &year,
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
        Self {
            api_url,
            email,
            username,
            global_name,
            password,
            confirm_password,
            day,
            year,
            month: None,
            password_visible: false,
            submitted_once: false,
            api_error: None,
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
            date_of_birth: format!(
                "{}-{}-{}",
                text(&self.year),
                self.month.as_deref().unwrap_or_default(),
                text(&self.day)
            ),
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
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.is_pending = false;
                match result {
                    Ok(token) => cx.emit(RegisterEvent::Registered(token)),
                    Err(error) => {
                        if let Some(last) = rest_error(&error).and_then(|rest_error| {
                            rest_error.errors.iter().rev().find_map(|field_error| {
                                RegisterField::from_path(&field_error.path)
                                    .map(|field| (field, field_error.message.clone()))
                            })
                        }) {
                            view.api_error = Some(last);
                        }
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
                self.api_error
                    .as_ref()
                    .filter(|(error_field, _message)| *error_field == field)
                    .map(|(_field, text)| message(text.clone())),
            )
            .collect()
    }
}

fn field_label(label: &str, required: bool, level: TypographyLevel, cx: &gpui::App) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .typography(level)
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
        let shadow = cx.theme().shadow(CARD_SHADOW.resolve(breakpoint));
        let label_level = LABEL_LEVEL.resolve(breakpoint);
        let input_size = INPUT_SIZE.resolve(breakpoint);
        let small_size = SMALL_FIELD_SIZE.resolve(breakpoint);
        let field_gap = FIELD_GAP.resolve(breakpoint);
        let card_width = (viewport_width * CARD_WIDTH_FRACTION.resolve(breakpoint))
            .min(CARD_MAX_WIDTH.resolve(breakpoint));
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
                .child(field_label(label, required, label_level, cx))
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
        let month_options: Vec<SelectOption> = MONTHS
            .iter()
            .map(|(value, label)| SelectOption {
                value: (*value).into(),
                label: t(label).into(),
                variant: None,
                content: None,
            })
            .collect();
        let month_view = cx.weak_entity();
        let date_of_birth = div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(field_gap))
            .child(field_label(
                &t("auth:register.dateOfBirth"),
                true,
                label_level,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .gap(theme_spacing(3.0))
                    .child(
                        Select::new(
                            "register-month",
                            SelectProps {
                                color: ColorValue::Theme(Color::Neutral),
                                variant: Variant::Outlined,
                                size: small_size,
                                ..SelectProps::default()
                            },
                            month_options,
                            self.month.clone(),
                        )
                        .placeholder(t("auth:dob.selectMonth"))
                        .on_change(move |value, _window, cx| {
                            let _ = month_view.update(cx, |view, cx| {
                                view.month = Some(value);
                                cx.notify();
                            });
                        }),
                    )
                    .child(Input::new(
                        "register-day",
                        &self.day,
                        InputProps {
                            full_width: true,
                            size: input_size,
                            ..InputProps::default()
                        },
                    ))
                    .child(Input::new(
                        "register-year",
                        &self.year,
                        InputProps {
                            full_width: true,
                            size: small_size,
                            ..InputProps::default()
                        },
                    )),
            )
            .children(self.field_messages(RegisterField::DateOfBirth, &client_errors, cx));
        let page = div()
            .min_h_full()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .px(px(PAGE_PADDING_INLINE.resolve(breakpoint)))
            .py(px(PAGE_PADDING_BLOCK.resolve(breakpoint)))
            .on_key_down(
                cx.listener(|view, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "enter" {
                        view.submit(cx);
                    }
                }),
            )
            .children(self.toast_host.clone())
            .child(
                paper(PaperProps::default(), cx)
                    .id("register-card")
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        mutualzz_ui::QUICK_TRANSITION,
                        gpui::css_ease,
                    )
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .w(px(card_width))
                    .py(px(CARD_PADDING_BLOCK.resolve(breakpoint)))
                    .px(px(CARD_PADDING_INLINE.resolve(breakpoint)))
                    .rounded(px(CARD_RADIUS.resolve(breakpoint)))
                    .gap(px(CARD_GAP.resolve(breakpoint)))
                    .shadow(shadow)
                    .child(
                        div()
                            .typography(TITLE_LEVEL.resolve(breakpoint))
                            .text_size(px(TITLE_FONT_SIZE.resolve(breakpoint)))
                            .text_center()
                            .child(t("auth:register.title")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .gap(theme_spacing(3.0))
                            .child(email)
                            .child(username)
                            .child(global_name)
                            .child(password)
                            .child(confirm_password)
                            .child(date_of_birth)
                            .child(
                                Button::new(
                                    "register-submit",
                                    t("auth:actions.createAccount"),
                                    ButtonProps {
                                        size: input_size,
                                        disabled: self.is_pending,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(cx.listener(|view, _event, _window, cx| view.submit(cx))),
                            )
                            .child(
                                Button::new(
                                    "register-discord",
                                    t("settings:discord.continueWithDiscord"),
                                    ButtonProps {
                                        size: input_size,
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
                            .id("register-login")
                            .flex()
                            .flex_row()
                            .justify_center()
                            .cursor_pointer()
                            .typography(FOOTER_LEVEL.resolve(breakpoint))
                            .text_size(px(FOOTER_FONT_SIZE.resolve(breakpoint)))
                            .on_click(cx.listener(|_view, _event, _window, cx| {
                                cx.emit(RegisterEvent::OpenLogin)
                            }))
                            .child(t("auth:register.hasAccount"))
                            .child(
                                div()
                                    .text_color(info)
                                    .underline()
                                    .child(t("auth:actions.login")),
                            ),
                    ),
            );
        div()
            .id("register-page")
            .size_full()
            .overflow_y_scroll()
            .child(page)
    }
}

const PAGE_PADDING_INLINE: Responsive<f32> = Responsive {
    xs: 8.0,
    sm: Some(24.0),
    md: Some(40.0),
    lg: None,
    xl: None,
};
const PAGE_PADDING_BLOCK: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: Some(48.0),
    lg: None,
    xl: None,
};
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
    md: None,
    lg: None,
    xl: None,
};
const TITLE_FONT_SIZE: Responsive<f32> = Responsive {
    xs: 20.0,
    sm: Some(24.0),
    md: Some(32.0),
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
const SMALL_FIELD_SIZE: Responsive<SizeValue> = Responsive {
    xs: SizeValue::Size(Size::Sm),
    sm: Some(SizeValue::Size(Size::Md)),
    md: None,
    lg: None,
    xl: None,
};
const FOOTER_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: None,
    lg: None,
    xl: None,
};
const FOOTER_FONT_SIZE: Responsive<f32> = Responsive {
    xs: 15.2,
    sm: Some(17.6),
    md: None,
    lg: None,
    xl: None,
};
