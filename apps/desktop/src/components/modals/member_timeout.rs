use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Subscription, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, Modal, ModalCloseHandler,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{FormDone, modal_card};

const TIMEOUT_DURATIONS: [(&str, i64); 6] = [
    ("seconds60", 60),
    ("minutes5", 300),
    ("minutes10", 600),
    ("hour1", 3600),
    ("day1", 86400),
    ("week1", 604800),
];

pub struct MemberTimeoutProps {
    pub rest: RestClient,
    pub space_id: String,
    pub user_id: String,
    pub name: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct MemberTimeoutState {
    reason: Entity<InputState>,
    duration_seconds: i64,
    edited: bool,
    timing_out: bool,
    _subscription: Subscription,
}

impl MemberTimeoutState {
    fn time_out(
        &mut self,
        rest: RestClient,
        space_id: String,
        user_id: String,
        name: String,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        let reason = self.edited.then(|| self.reason.read(cx).text().to_owned());
        let timeout_until = (chrono::Utc::now() + chrono::Duration::seconds(self.duration_seconds))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        self.timing_out = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.timeout_member(&space_id, &user_id, Some(timeout_until), reason.as_deref())
                .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.timing_out = false;
                match result {
                    Ok(_) => {
                        crate::components::toast::show_success(
                            t_args("space:moderation.timeoutSuccess", &[("name", &name)]),
                            cx,
                        );
                        on_done(cx);
                    }
                    Err(error) => crate::components::toast::show_error(error.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn member_timeout(props: MemberTimeoutProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("timeout-member-{}", props.user_id)),
        cx,
        |_window, cx| {
            let reason = cx.new(InputState::new);
            let subscription = cx.subscribe(
                &reason,
                |state: &mut MemberTimeoutState, _input, _event: &InputStateEvent, cx| {
                    state.edited = true;
                    cx.notify();
                },
            );
            MemberTimeoutState {
                reason,
                duration_seconds: TIMEOUT_DURATIONS[0].1,
                edited: false,
                timing_out: false,
                _subscription: subscription,
            }
        },
    );
    let snapshot = state.read(cx);
    let reason = snapshot.reason.clone();
    let timing_out = snapshot.timing_out;
    let duration_seconds = snapshot.duration_seconds;
    let secondary = cx.theme().typography.colors.secondary;
    let field = input_with_label(
        InputWithLabelProps {
            id: "member-timeout-reason".into(),
            label: t("space:moderation.reasonForTimeout").into(),
            description: None,
            required: false,
            api_error: None,
            disabled: false,
            end_decorator: None,
        },
        &reason,
        window,
        cx,
    );
    let durations = TIMEOUT_DURATIONS.map(|(key, seconds)| {
        let selected = duration_seconds == seconds;
        let state = state.clone();
        Button::new(
            SharedString::from(format!("member-timeout-duration-{seconds}")),
            t(&format!("space:moderation.timeoutDurations.{key}")),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: if selected {
                    Variant::Solid
                } else {
                    Variant::Soft
                },
                color: if selected {
                    Color::Primary.into()
                } else {
                    Color::Neutral.into()
                },
                selected,
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, _window, cx| {
            state.update(cx, |state, cx| {
                state.duration_seconds = seconds;
                cx.notify();
            });
        })
    });
    let cancel = props.on_close.clone();
    let name = props.name.clone();
    let rest = props.rest;
    let space_id = props.space_id;
    let user_id = props.user_id;
    let on_done = props.on_done;
    let timeout_name = name.clone();
    Modal::new(
        "member-timeout-modal",
        props.on_close,
        modal_card(false, window, cx)
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(5.0))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_weight(FontWeight::BOLD)
                            .child(t_args("space:moderation.timeoutTitle", &[("name", &name)])),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .child(t_args("space:moderation.timeoutBody", &[("name", &name)])),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.25))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("space:moderation.timeoutDuration")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(theme_spacing(0.75))
                                    .children(durations),
                            ),
                    )
                    .child(field),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .child(
                        Button::new(
                            "member-timeout-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                expand: true,
                                disabled: timing_out,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                    .child(
                        Button::new(
                            "member-timeout-confirm",
                            t("space:actions.timeout"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                expand: true,
                                disabled: timing_out,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            state.update(cx, |state, cx| {
                                state.time_out(
                                    rest.clone(),
                                    space_id.clone(),
                                    user_id.clone(),
                                    timeout_name.clone(),
                                    on_done.clone(),
                                    cx,
                                )
                            });
                        }),
                    ),
            ),
    )
    .show_close_button(false)
    .into_any_element()
}
