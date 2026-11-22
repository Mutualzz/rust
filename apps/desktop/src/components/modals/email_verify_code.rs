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

pub struct EmailVerifyCodeProps {
    pub rest: RestClient,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

pub fn email_verify_code(
    props: EmailVerifyCodeProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let form = window.use_keyed_state("email-verify-code-form", cx, |_window, cx| {
        ModalFormState::new(&[InputType::Text], cx)
    });
    let state = form.read(cx);
    let pending = state.pending;
    let code_field = input_with_label(
        InputWithLabelProps {
            id: "email-verify-code".into(),
            label: t("settings:account.code").into(),
            description: None,
            required: true,
            api_error: state.error.clone().map(Into::into),
            disabled: false,
            end_decorator: None,
        },
        &state.inputs[CODE],
        window,
        cx,
    );
    let submit_form = form.clone();
    let rest = props.rest;
    let on_done = props.on_done;
    Modal::new(
        "email-verification",
        props.on_close.clone(),
        modal_card(false, window, cx)
            .child(modal_title(t("settings:account.emailVerification"), None))
            .child(code_field)
            .child(modal_actions(
                ModalActionsProps {
                    id: "email-verification",
                    confirm_label: t("settings:account.verify").into(),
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
                        let done_form = cx.weak_entity();
                        let finish: FormDone = Rc::new(move |cx| {
                            let _ = done_form.update(cx, |form, _cx| form.error = None);
                            on_done(cx);
                        });
                        form.submit(
                            async move { rest.verify_email(&code).await },
                            FormErrorMode::Message,
                            finish,
                            cx,
                        );
                    });
                }),
            )),
    )
    .into_any_element()
}
