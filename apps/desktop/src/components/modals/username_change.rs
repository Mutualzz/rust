use gpui::{AnyElement, App, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{InputType, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{
    FormDone, FormErrorMode, ModalActionsProps, ModalFormState, modal_actions, modal_card,
    modal_title,
};

const USERNAME: usize = 0;
const PASSWORD: usize = 1;

pub struct UsernameChangeProps {
    pub rest: RestClient,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

pub fn username_change(
    props: UsernameChangeProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let form = window.use_keyed_state("username-change-form", cx, |_window, cx| {
        ModalFormState::new(&[InputType::Text, InputType::Password], cx)
    });
    let state = form.read(cx);
    let pending = state.pending;
    let username_field = input_with_label(
        InputWithLabelProps {
            id: "username-change-username".into(),
            label: t("settings:account.newUsername").into(),
            description: None,
            required: true,
            api_error: state.field_error("username"),
            disabled: false,
            end_decorator: None,
        },
        &state.inputs[USERNAME],
        window,
        cx,
    );
    let password_field = input_with_label(
        InputWithLabelProps {
            id: "username-change-password".into(),
            label: t("settings:account.currentPasswordShort").into(),
            description: None,
            required: true,
            api_error: state.field_error("password"),
            disabled: false,
            end_decorator: None,
        },
        &state.inputs[PASSWORD],
        window,
        cx,
    );
    let submit_form = form.clone();
    let rest = props.rest;
    let on_done = props.on_done;
    Modal::new(
        "change-username",
        props.on_close.clone(),
        modal_card(false, window, cx)
            .child(modal_title(t("settings:account.changingUsername"), None))
            .child(username_field)
            .child(password_field)
            .child(modal_actions(
                ModalActionsProps {
                    id: "change-username",
                    confirm_label: t("settings:account.change").into(),
                    confirm_color: Color::Success,
                    pending,
                    confirm_disabled: pending,
                },
                props.on_close,
                std::rc::Rc::new(move |_window, cx| {
                    let rest = rest.clone();
                    let on_done = on_done.clone();
                    submit_form.update(cx, |form, cx| {
                        let username = form.value(USERNAME, cx);
                        let password = form.value(PASSWORD, cx);
                        form.submit(
                            async move { rest.change_username(&username, &password).await },
                            FormErrorMode::MergeFields,
                            on_done,
                            cx,
                        );
                    });
                }),
            )),
    )
    .into_any_element()
}
