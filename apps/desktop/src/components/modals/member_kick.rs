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
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{FormDone, modal_card};

pub struct MemberKickProps {
    pub rest: RestClient,
    pub space_id: String,
    pub user_id: String,
    pub username: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct MemberKickState {
    reason: Entity<InputState>,
    edited: bool,
    kicking: bool,
    _subscription: Subscription,
}

impl MemberKickState {
    fn kick(
        &mut self,
        rest: RestClient,
        space_id: String,
        user_id: String,
        username: String,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        let reason = if self.edited {
            self.reason.read(cx).text().to_owned()
        } else {
            t("space:bans.noReason")
        };
        self.kicking = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.kick_member(&space_id, &user_id, &reason).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.kicking = false;
                if result.is_ok() {
                    crate::components::toast::show_success(
                        t_args("space:moderation.kickSuccess", &[("name", &username)]),
                        cx,
                    );
                    on_done(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn member_kick(props: MemberKickProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("kick-member-{}", props.user_id)),
        cx,
        |_window, cx| {
            let reason = cx.new(InputState::new);
            let subscription = cx.subscribe(
                &reason,
                |state: &mut MemberKickState, _input, _event: &InputStateEvent, cx| {
                    state.edited = true;
                    cx.notify();
                },
            );
            MemberKickState {
                reason,
                edited: false,
                kicking: false,
                _subscription: subscription,
            }
        },
    );
    let snapshot = state.read(cx);
    let reason = snapshot.reason.clone();
    let kicking = snapshot.kicking;
    let secondary = cx.theme().typography.colors.secondary;
    let field = input_with_label(
        InputWithLabelProps {
            id: "member-kick-reason".into(),
            label: t("space:moderation.reasonForKick").into(),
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
    let cancel = props.on_close.clone();
    let username = props.username.clone();
    let rest = props.rest;
    let space_id = props.space_id;
    let user_id = props.user_id;
    let on_done = props.on_done;
    let kick_username = username.clone();
    Modal::new(
        "member-kick-modal",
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
                            .child(t_args(
                                "space:moderation.kickFromSpaceTitle",
                                &[("name", &username)],
                            )),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .child(t_args("space:moderation.kickBody", &[("name", &username)])),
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
                            "member-kick-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                expand: true,
                                disabled: kicking,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                    .child(
                        Button::new(
                            "member-kick-confirm",
                            t("space:actions.kick"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                expand: true,
                                disabled: kicking,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            state.update(cx, |state, cx| {
                                state.kick(
                                    rest.clone(),
                                    space_id.clone(),
                                    user_id.clone(),
                                    kick_username.clone(),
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
