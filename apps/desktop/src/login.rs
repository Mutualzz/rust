use gpui::{
    App, Context, Entity, EventEmitter, Focusable, KeyBinding, SharedString, Task, Window, actions,
    div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::login;

use mutualzz_ui::{ActiveTheme, TextInput};

actions!(login_view, [Submit, FocusNextField]);

const KEY_CONTEXT: &str = "LoginView";

pub fn bind_login_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Submit, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", FocusNextField, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", FocusNextField, Some(KEY_CONTEXT)),
    ]);
}

pub struct LoggedIn {
    pub token: String,
}

pub struct LoginView {
    api_url: String,
    identifier_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    error: Option<SharedString>,
    is_submitting: bool,
    _login_task: Option<Task<()>>,
}

impl EventEmitter<LoggedIn> for LoginView {}

impl LoginView {
    pub fn new(
        api_url: String,
        notice: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let identifier_input = cx.new(|cx| TextInput::new("Username or email", false, cx));
        let password_input = cx.new(|cx| TextInput::new("Password", true, cx));
        window.focus(&identifier_input.focus_handle(cx), cx);

        Self {
            api_url,
            identifier_input,
            password_input,
            error: notice,
            is_submitting: false,
            _login_task: None,
        }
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
            self.error = Some("Enter your username or email and your password.".into());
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
                    Ok(token) => cx.emit(LoggedIn { token }),
                    Err(error) => view.error = Some(format!("{error:#}").into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for LoginView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let field_label = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(colors.text_muted)
                .child(text)
        };

        let button_label = if self.is_submitting {
            "Logging in…"
        } else {
            "Log in"
        };

        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::focus_next_field))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colors.background)
            .text_color(colors.text_primary)
            .child(
                div()
                    .w(px(400.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_8()
                    .rounded_lg()
                    .bg(colors.surface)
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Welcome back"),
                    )
                    .child(
                        div()
                            .pb_4()
                            .text_sm()
                            .text_color(colors.text_muted)
                            .child("Log in to Mutualzz"),
                    )
                    .child(field_label("USERNAME OR EMAIL"))
                    .child(self.identifier_input.clone())
                    .child(div().pt_2().child(field_label("PASSWORD")))
                    .child(self.password_input.clone())
                    .children(self.error.clone().map(|error| {
                        div()
                            .pt_1()
                            .text_sm()
                            .text_color(colors.danger)
                            .child(error)
                    }))
                    .child(
                        div()
                            .id("login-button")
                            .mt_4()
                            .py_2()
                            .flex()
                            .justify_center()
                            .rounded_md()
                            .bg(colors.primary)
                            .text_color(colors.on_primary)
                            .when(!self.is_submitting, |button| {
                                button
                                    .cursor_pointer()
                                    .hover(|style| style.bg(colors.primary_hover))
                            })
                            .when(self.is_submitting, |button| button.opacity(0.6))
                            .child(button_label)
                            .on_click(cx.listener(|view, _event, window, cx| {
                                view.submit(&Submit, window, cx);
                            })),
                    ),
            )
    }
}
