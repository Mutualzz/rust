use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::rest_message;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DateTimeInputEvent, DateTimeInputState, Input, InputProps,
    InputState, InputStateEvent, PaperProps, StyledTypography, paper,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::button;
use crate::components::toast::ToastHost;

const CARD_MAX_WIDTH: f32 = 480.0;

pub struct DiscordRegistered(pub String);

pub struct RegisterDiscordView {
    api_url: String,
    pending_id: String,
    username: Entity<InputState>,
    global_name: Entity<InputState>,
    date_of_birth: Entity<DateTimeInputState>,
    error: Option<SharedString>,
    is_pending: bool,
    toast_host: Option<Entity<ToastHost>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DiscordRegistered> for RegisterDiscordView {}

impl RegisterDiscordView {
    pub fn new(
        api_url: String,
        pending_id: String,
        toast_host: Option<Entity<ToastHost>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let username = cx.new(InputState::new);
        let global_name = cx.new(InputState::new);
        let date_of_birth = cx.new(|cx| {
            DateTimeInputState::new("discord-register-date-of-birth-field", cx).with_date_only()
        });
        let mut subscriptions: Vec<Subscription> = [&username, &global_name]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_view, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        subscriptions.push(cx.subscribe(
            &date_of_birth,
            |_view, _input, _event: &DateTimeInputEvent, cx| cx.notify(),
        ));
        Self {
            api_url,
            pending_id,
            username,
            global_name,
            date_of_birth,
            error: None,
            is_pending: false,
            toast_host,
            _subscriptions: subscriptions,
        }
    }

    fn complete(&mut self, cx: &mut Context<Self>) {
        let username = self.username.read(cx).text().to_owned();
        let global_name = self.global_name.read(cx).text().to_owned();
        let Some(date_of_birth) = self
            .date_of_birth
            .read(cx)
            .date()
            .map(|date| date.format("%Y-%m-%d").to_string())
        else {
            return;
        };
        if self.is_pending || username.is_empty() {
            return;
        }
        let api_url = self.api_url.clone();
        let pending_id = self.pending_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::complete_discord_signup(
                &api_url,
                &pending_id,
                &username,
                (!global_name.is_empty()).then_some(global_name.as_str()),
                &date_of_birth,
            )
            .await
        });
        self.is_pending = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.is_pending = false;
                match result {
                    Ok(token) => cx.emit(DiscordRegistered(token)),
                    Err(error) => view.error = Some(rest_message(&error).into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn labelled_input(id: &'static str, label: &str, input: &Entity<InputState>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::MEDIUM)
                .child(label.to_owned()),
        )
        .child(Input::new(id, input, InputProps::default()))
        .into_any_element()
}

impl Render for RegisterDiscordView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        if self.pending_id.is_empty() {
            return div()
                .text_center()
                .p(theme_spacing(4.0))
                .child(t("settings:discordAuth.invalidCallback"))
                .into_any_element();
        }
        let disabled = self.is_pending
            || self.username.read(cx).text().is_empty()
            || self.date_of_birth.read(cx).date().is_none();
        div()
            .size_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .children(self.toast_host.clone())
            .child(
                paper(PaperProps::default(), cx)
                    .flex_col()
                    .gap(theme_spacing(2.0))
                    .px(theme_spacing(4.0))
                    .py(theme_spacing(4.0))
                    .max_w(px(CARD_MAX_WIDTH))
                    .w_full()
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .child(t("settings:discordAuth.completeTitle")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(theme.typography.colors.muted)
                            .child(t("settings:discordAuth.completeDescription")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(theme_spacing(1.5))
                            .child(labelled_input(
                                "discord-register-username",
                                &t("auth:register.username"),
                                &self.username,
                            ))
                            .child(labelled_input(
                                "discord-register-display-name",
                                &t("settings:discordAuth.displayName"),
                                &self.global_name,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(theme_spacing(0.75))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(t("settings:discordAuth.dateOfBirth")),
                                    )
                                    .child(Input::date_time(
                                        "discord-register-date-of-birth",
                                        &self.date_of_birth,
                                        InputProps::default(),
                                    )),
                            )
                            .children(self.error.clone().map(|error| {
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(theme.colors.danger)
                                    .child(error)
                            }))
                            .child(
                                Button::new(
                                    "discord-register-submit",
                                    t("settings:discordAuth.finishSignup"),
                                    ButtonProps {
                                        disabled,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(
                                    cx.listener(|view, _event, _window, cx| view.complete(cx)),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
