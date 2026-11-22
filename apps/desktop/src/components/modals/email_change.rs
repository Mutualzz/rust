use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_ui::{InputType, Modal, ModalCloseHandler};
use mutualzz_ui_core::Color;

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{
    FormDone, FormErrorMode, ModalActionsProps, ModalFormState, modal_actions, modal_card,
    modal_title,
};

const CODE: usize = 0;
const EMAIL: usize = 1;

pub struct EmailChangeProps {
    pub rest: RestClient,
    pub needs_code: bool,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

pub fn email_change(props: EmailChangeProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let form = window.use_keyed_state("email-change-form", cx, |_window, cx| {
        ModalFormState::new(&[InputType::Text, InputType::Text], cx)
    });
    let state = form.read(cx);
    let pending = state.pending;
    let needs_code = props.needs_code;
    let code_field = needs_code.then(|| {
        input_with_label(
            InputWithLabelProps {
                id: "email-change-code".into(),
                label: t("settings:account.code").into(),
                description: None,
                required: true,
                api_error: state.field_error("code"),
                disabled: false,
                end_decorator: None,
            },
            &state.inputs[CODE],
            window,
            cx,
        )
    });
    let email_field = input_with_label(
        InputWithLabelProps {
            id: "email-change-email".into(),
            label: t("settings:account.newEmail").into(),
            description: None,
            required: true,
            api_error: state.field_error("email"),
            disabled: false,
            end_decorator: None,
        },
        &state.inputs[EMAIL],
        window,
        cx,
    );
    let submit_form = form.clone();
    let rest = props.rest;
    let on_done = props.on_done;
    Modal::new(
        "email-change",
        props.on_close.clone(),
        modal_card(false, window, cx)
            .child(modal_title(t("settings:account.confirmCurrentEmail"), None))
            .children(code_field)
            .child(email_field)
            .child(modal_actions(
                ModalActionsProps {
                    id: "email-change",
                    confirm_label: t("settings:account.confirm").into(),
                    confirm_color: Color::Success,
                    pending,
                    confirm_disabled: pending,
                },
                props.on_close,
                Rc::new(move |_window, cx| {
                    let rest = rest.clone();
                    let on_done = on_done.clone();
                    submit_form.update(cx, |form, cx| {
                        let code = form.value(CODE, cx);
                        let email = form.value(EMAIL, cx);
                        form.submit(
                            async move {
                                if needs_code {
                                    rest.change_email(&code, &email).await
                                } else {
                                    rest.change_email_unverified(&email).await
                                }
                            },
                            FormErrorMode::ReplaceFields,
                            on_done,
                            cx,
                        );
                    });
                }),
            )),
    )
    .into_any_element()
}
