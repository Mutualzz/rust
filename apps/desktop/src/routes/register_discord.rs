use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::rest_message;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent,
    StyledTypography,
};
use mutualzz_ui_core::{
    Responsive, Size, SizeValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use crate::components::button;
use crate::components::dob_input::{DateOfBirthChanged, DateOfBirthSelects};
use crate::components::onboarding::language_select::language_select;
use crate::components::onboarding::onboarding_frame::{OnboardingFrameProps, onboarding_frame};
use crate::components::onboarding::onboarding_heading::onboarding_heading;
use crate::components::onboarding::onboarding_progress::{
    ProgressStep, account_steps, onboarding_progress,
};
use crate::components::toast::ToastHost;

const CARD_WIDTH: f32 = 480.0;
const FIELD_SIZE: Responsive<SizeValue> = Responsive {
    xs: SizeValue::Size(Size::Md),
    sm: Some(SizeValue::Size(Size::Lg)),
    md: None,
    lg: None,
    xl: None,
};

pub struct DiscordRegistered(pub String);

pub struct RegisterDiscordView {
    api_url: String,
    pending_id: String,
    verifier: String,
    username: Entity<InputState>,
    global_name: Entity<InputState>,
    date_of_birth: Entity<DateOfBirthSelects>,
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
        verifier: String,
        toast_host: Option<Entity<ToastHost>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let username = cx.new(InputState::new);
        let global_name = cx.new(InputState::new);
        let date_of_birth =
            cx.new(|cx| DateOfBirthSelects::new("discord-register-date-of-birth", cx));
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
            |_view, _selects, _event: &DateOfBirthChanged, cx| cx.notify(),
        ));
        Self {
            api_url,
            pending_id,
            verifier,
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
        if !self.date_of_birth.read(cx).is_complete(cx) {
            return;
        }
        let date_of_birth = self.date_of_birth.read(cx).value(cx);
        if self.is_pending || username.is_empty() {
            return;
        }
        let api_url = self.api_url.clone();
        let pending_id = self.pending_id.clone();
        let verifier = self.verifier.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::complete_discord_signup(
                &api_url,
                &pending_id,
                &username,
                (!global_name.is_empty()).then_some(global_name.as_str()),
                &date_of_birth,
                &verifier,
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

fn labelled_input(
    id: &'static str,
    label: &str,
    input: &Entity<InputState>,
    size: SizeValue,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::MEDIUM)
                .child(label.to_owned()),
        )
        .child(Input::new(
            id,
            input,
            InputProps {
                full_width: true,
                size,
                ..InputProps::default()
            },
        ))
        .into_any_element()
}

impl Render for RegisterDiscordView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().colors.danger;
        let field_size = FIELD_SIZE.resolve(breakpoint_for_width(f32::from(
            window.viewport_size().width,
        )));
        if self.pending_id.is_empty() {
            return div()
                .text_center()
                .p(theme_spacing(4.0))
                .child(t("settings:discordAuth.invalidCallback"))
                .into_any_element();
        }
        let disabled = self.is_pending
            || self.username.read(cx).text().is_empty()
            || !self.date_of_birth.read(cx).is_complete(cx);
        let content = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme_spacing(6.0))
            .child(onboarding_heading(
                t("settings:discordAuth.completeTitle"),
                Some(t("settings:discordAuth.completeDescription")),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(4.0))
                    .child(labelled_input(
                        "discord-register-username",
                        &t("auth:register.username"),
                        &self.username,
                        field_size,
                    ))
                    .child(labelled_input(
                        "discord-register-display-name",
                        &t("settings:discordAuth.displayName"),
                        &self.global_name,
                        field_size,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.75))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t("settings:discordAuth.dateOfBirth")),
                            )
                            .child(self.date_of_birth.clone()),
                    )
                    .children(self.error.clone().map(|error| {
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error)
                    }))
                    .child(
                        Button::new(
                            "discord-register-submit",
                            t("settings:discordAuth.finishSignup"),
                            ButtonProps {
                                size: field_size,
                                full_width: true,
                                disabled,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(|view, _event, _window, cx| view.complete(cx))),
                    )
                    .child(crate::components::onboarding::legal_consent::legal_consent(
                        "discord-register",
                        cx,
                    )),
            )
            .into_any_element();
        let header = onboarding_progress(&account_steps(false), ProgressStep::Account, cx);
        let footer = language_select(cx);
        let frame = onboarding_frame(
            OnboardingFrameProps {
                header: Some(header),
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
            .size_full()
            .children(self.toast_host.clone())
            .child(frame)
            .into_any_element()
    }
}
