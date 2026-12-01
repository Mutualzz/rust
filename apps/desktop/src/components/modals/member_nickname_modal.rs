use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    Button, ButtonProps, InputState, InputStateEvent, Modal, ModalCloseHandler, StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{FormDone, modal_card};
use crate::components::profile::editor::utils::space_profile_draft::SPACE_NICKNAME_MAX_LENGTH;

pub type SaveSpaceProfile =
    Rc<dyn Fn(String, serde_json::Value, &mut App) -> gpui::Task<Result<(), String>>>;

const MODAL_WIDTH: f32 = 420.0;

pub struct MemberNicknameProps {
    pub space_id: String,
    pub user_id: String,
    pub name: String,
    pub placeholder: String,
    pub nickname: Option<String>,
    pub on_save: SaveSpaceProfile,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct MemberNicknameState {
    input: Entity<InputState>,
    saving: bool,
    space_id: String,
    user_id: String,
    name: String,
    on_save: SaveSpaceProfile,
    on_done: FormDone,
    _subscription: Subscription,
}

impl MemberNicknameState {
    fn save(&mut self, nickname: String, cx: &mut Context<Self>) {
        self.saving = true;
        cx.notify();
        let name = self.name.clone();
        let on_done = self.on_done.clone();
        let request = (self.on_save)(
            self.space_id.clone(),
            serde_json::json!({ "nickname": nickname, "userId": self.user_id }),
            cx,
        );
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                match result {
                    Ok(()) => {
                        crate::components::toast::show_success(
                            t_args("space:spaceProfile.nicknameChanged", &[("name", &name)]),
                            cx,
                        );
                        on_done(cx);
                    }
                    Err(message) => crate::components::toast::show_error(
                        if message.is_empty() {
                            t("space:spaceProfile.failed").to_owned()
                        } else {
                            message
                        },
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn member_nickname_modal(
    props: MemberNicknameProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let initial_nickname = props.nickname.clone().unwrap_or_default();
    let placeholder = props.placeholder.clone();
    let space_id = props.space_id.clone();
    let user_id = props.user_id.clone();
    let name = props.name.clone();
    let on_save = props.on_save.clone();
    let on_done = props.on_done.clone();
    let state = window.use_keyed_state(
        SharedString::from(format!(
            "member-nickname-{}-{}",
            props.space_id, props.user_id
        )),
        cx,
        move |window, cx| {
            let input = cx.new(|cx| {
                InputState::new(cx)
                    .with_max_length(SPACE_NICKNAME_MAX_LENGTH)
                    .with_placeholder(placeholder)
            });
            input.update(cx, |input, cx| {
                input.set_content(initial_nickname, window, cx)
            });
            let subscription = cx
                .subscribe(&input, |_state, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                });
            MemberNicknameState {
                input,
                saving: false,
                space_id,
                user_id,
                name,
                on_save,
                on_done,
                _subscription: subscription,
            }
        },
    );
    let snapshot = state.read(cx);
    let input = snapshot.input.clone();
    let saving = snapshot.saving;
    let field = input_with_label(
        InputWithLabelProps {
            id: "member-nickname-input".into(),
            label: t("space:spaceProfile.nickname").into(),
            description: None,
            required: false,
            api_error: None,
            disabled: false,
            end_decorator: None,
        },
        &input,
        window,
        cx,
    );
    let save_button = |id: &'static str, label: &str, color: Color, clear: bool| {
        let state = state.clone();
        let input = input.clone();
        Button::new(
            id,
            label,
            ButtonProps {
                color: color.into(),
                expand: true,
                disabled: saving && clear,
                loading: saving && !clear,
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, _window, cx| {
            let nickname = if clear {
                String::new()
            } else {
                input.read(cx).text().to_owned()
            };
            state.update(cx, |state, cx| state.save(nickname, cx));
        })
    };
    let has_nickname = props
        .nickname
        .as_deref()
        .is_some_and(|nickname| !nickname.is_empty());
    let cancel = props.on_close.clone();
    Modal::new(
        "member-nickname-modal",
        props.on_close.clone(),
        modal_card(false, window, cx)
            .w(px(MODAL_WIDTH))
            .max_w_full()
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .child(t_args(
                        "space:spaceProfile.changeNicknameTitle",
                        &[("name", &props.name)],
                    )),
            )
            .child(field)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .child(
                        Button::new(
                            "member-nickname-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                expand: true,
                                disabled: saving,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                    .when(has_nickname, |row| {
                        row.child(save_button(
                            "member-nickname-reset",
                            &t("space:spaceProfile.resetNickname"),
                            Color::Neutral,
                            true,
                        ))
                    })
                    .child(save_button(
                        "member-nickname-save",
                        &t("space:spaceProfile.save"),
                        Color::Primary,
                        false,
                    )),
            ),
    )
    .show_close_button(false)
    .into_any_element()
}
