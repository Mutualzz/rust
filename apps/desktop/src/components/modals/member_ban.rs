use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Subscription, Window, div,
    prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::{RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, Modal, ModalCloseHandler, Radio,
    RadioProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, ColorValue, SizeValue, TypographyLevel, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{FormDone, modal_card};

const RADIO_SIZE: f32 = 18.0;
const DEFAULT_TIMEFRAME: i64 = 3600;
const BAN_REASONS: [&str; 3] = [
    "space:moderation.banReasons.suspicious",
    "space:moderation.banReasons.compromised",
    "space:moderation.banReasons.breakingRules",
];
const OTHER_REASON: &str = "space:moderation.banReasons.other";
const DELETE_MESSAGE_OPTIONS: [(&str, i64); 5] = [
    ("space:moderation.deleteMessages.dontDeleteMessages", 0),
    ("space:moderation.deleteMessages.lastHour", 3600),
    ("space:moderation.deleteMessages.last24Hours", 86400),
    ("space:moderation.deleteMessages.last7Days", 604800),
    ("space:moderation.deleteMessages.deleteAllMessages", -1),
];

pub struct MemberBanProps {
    pub rest: RestClient,
    pub space_id: String,
    pub user_id: String,
    pub name: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct MemberBanState {
    reason: Option<String>,
    other_selected: bool,
    other_reason: Entity<InputState>,
    delete_message_timeframe: i64,
    reason_error: Option<String>,
    banning: bool,
    _subscription: Subscription,
}

impl MemberBanState {
    fn select_reason(&mut self, reason: &str, cx: &mut Context<Self>) {
        self.reason = Some(reason.to_owned());
        self.other_selected = false;
        cx.notify();
    }

    fn select_other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reason = Some(String::new());
        self.other_reason
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        self.other_selected = true;
        cx.notify();
    }

    fn ban(
        &mut self,
        rest: RestClient,
        space_id: String,
        user_id: String,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        let reason = self.reason.clone();
        let timeframe = self.delete_message_timeframe;
        self.banning = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.ban_member(&space_id, &user_id, reason.as_deref(), timeframe)
                .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.banning = false;
                match result {
                    Ok(()) => on_done(cx),
                    Err(error) => {
                        let reason_error = rest_error(&error)
                            .into_iter()
                            .flat_map(|rest_error| rest_error.errors.iter())
                            .rfind(|field_error| field_error.path == "reason")
                            .map(|field_error| field_error.message.clone());
                        if reason_error.is_some() {
                            state.reason_error = reason_error;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn member_ban(props: MemberBanProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("ban-member-{}", props.user_id)),
        cx,
        |_window, cx| {
            let other_reason = cx.new(InputState::new);
            let subscription = cx.subscribe(
                &other_reason,
                |state: &mut MemberBanState, input, _event: &InputStateEvent, cx| {
                    state.reason = Some(input.read(cx).text().to_owned());
                    cx.notify();
                },
            );
            MemberBanState {
                reason: None,
                other_selected: false,
                other_reason,
                delete_message_timeframe: DEFAULT_TIMEFRAME,
                reason_error: None,
                banning: false,
                _subscription: subscription,
            }
        },
    );
    let snapshot = state.read(cx);
    let reason = snapshot.reason.clone();
    let other_selected = snapshot.other_selected;
    let other_reason = snapshot.other_reason.clone();
    let timeframe = snapshot.delete_message_timeframe;
    let reason_error = snapshot.reason_error.clone();
    let banning = snapshot.banning;
    let secondary = cx.theme().typography.colors.secondary;
    let danger = cx.theme().colors.danger;
    let radio_props = |checked: bool| RadioProps {
        color: ColorValue::Theme(Color::Neutral),
        size: SizeValue::Pixels(RADIO_SIZE),
        checked,
        ..RadioProps::default()
    };
    let mut radios: Vec<AnyElement> = BAN_REASONS
        .iter()
        .enumerate()
        .map(|(index, label_key)| {
            let select_state = state.clone();
            let label = t(label_key);
            Radio::new(
                ("ban-reason", index),
                radio_props(!other_selected && reason.as_deref() == Some(label.as_str())),
            )
            .label(label.clone())
            .on_select(move |_window, cx| {
                select_state.update(cx, |state, cx| state.select_reason(&label, cx))
            })
            .into_any_element()
        })
        .collect();
    let other_state = state.clone();
    radios.push(
        Radio::new("ban-reason-other", radio_props(other_selected))
            .label(t(OTHER_REASON))
            .on_select(move |window, cx| {
                other_state.update(cx, |state, cx| state.select_other(window, cx))
            })
            .into_any_element(),
    );
    if other_selected {
        radios.push(input_with_label(
            InputWithLabelProps {
                id: "member-ban-reason".into(),
                label: SharedString::default(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &other_reason,
            window,
            cx,
        ));
    }
    if let Some(error) = reason_error {
        radios.push(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(danger)
                .child(error)
                .into_any_element(),
        );
    }
    let timeframe_state = state.clone();
    let select = Select::new(
        "member-ban-timeframe",
        SelectProps::default(),
        DELETE_MESSAGE_OPTIONS
            .iter()
            .map(|(label, value)| SelectOption {
                value: value.to_string().into(),
                label: t(label).into(),
                variant: None,
                content: None,
            })
            .collect(),
        Some(timeframe.to_string().into()),
    )
    .on_change(move |value, _window, cx| {
        if let Ok(timeframe) = value.parse::<i64>() {
            timeframe_state.update(cx, |state, cx| {
                state.delete_message_timeframe = timeframe;
                cx.notify();
            });
        }
    });
    let cancel = props.on_close.clone();
    let rest = props.rest;
    let space_id = props.space_id;
    let user_id = props.user_id;
    let on_done = props.on_done;
    Modal::new(
        "member-ban-modal",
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
                            .typography(TypographyLevel::H6)
                            .text_color(secondary)
                            .font_weight(FontWeight::BOLD)
                            .child(t_args(
                                "space:moderation.banTitle",
                                &[("name", &props.name)],
                            )),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:moderation.reasonForBan")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(theme_spacing(2.5))
                            .children(radios),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .child(t("space:moderation.deleteRecentMessages")),
                            )
                            .child(select),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(theme_spacing(1.25))
                            .child(
                                Button::new(
                                    "member-ban-cancel",
                                    t("common:cancel"),
                                    ButtonProps {
                                        color: Color::Neutral.into(),
                                        expand: true,
                                        disabled: banning,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(move |_event, window, cx| cancel(window, cx)),
                            )
                            .child(
                                Button::new(
                                    "member-ban-confirm",
                                    t("space:actions.ban"),
                                    ButtonProps {
                                        color: Color::Danger.into(),
                                        expand: true,
                                        disabled: banning,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        state.update(cx, |state, cx| {
                                            state.ban(
                                                rest.clone(),
                                                space_id.clone(),
                                                user_id.clone(),
                                                on_done.clone(),
                                                cx,
                                            )
                                        });
                                    },
                                ),
                            ),
                    ),
            ),
    )
    .show_close_button(false)
    .into_any_element()
}
