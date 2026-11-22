use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_ui::{InputType, Modal, ModalCloseHandler};
use mutualzz_ui_core::{Color, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{
    FormDone, FormErrorMode, ModalActionsProps, ModalFormState, modal_actions, modal_card,
    modal_title,
};

const CURRENT_PASSWORD: usize = 0;
const NEW_PASSWORD: usize = 1;
const CONFIRM_NEW_PASSWORD: usize = 2;
const FIELDS: [(usize, &str, &str); 3] = [
    (
        CURRENT_PASSWORD,
        "currentPassword",
        "settings:account.currentPassword",
    ),
    (NEW_PASSWORD, "newPassword", "settings:account.newPassword"),
    (
        CONFIRM_NEW_PASSWORD,
        "confirmNewPassword",
        "settings:account.confirmNewPassword",
    ),
];

pub struct ChangePasswordProps {
    pub rest: RestClient,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

pub fn change_password(
    props: ChangePasswordProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let form = window.use_keyed_state("change-password-form", cx, |_window, cx| {
        ModalFormState::new(
            &[
                InputType::Password,
                InputType::Password,
                InputType::Password,
            ],
            cx,
        )
    });
    let state = form.read(cx);
    let pending = state.pending;
    let fields: Vec<AnyElement> = FIELDS
        .iter()
        .map(|(index, path, label)| {
            input_with_label(
                InputWithLabelProps {
                    id: format!("change-password-{path}").into(),
                    label: t(label).into(),
                    description: None,
                    required: true,
                    api_error: state.field_error(path),
                    disabled: false,
                    end_decorator: None,
                },
                &state.inputs[*index],
                window,
                cx,
            )
        })
        .collect();
    let submit_form = form.clone();
    let rest = props.rest;
    let on_done = props.on_done;
    Modal::new(
        "change-password",
        props.on_close.clone(),
        modal_card(true, window, cx)
            .child(modal_title(t("settings:account.changePassword"), None))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(5.0))
                    .children(fields),
            )
            .child(
                modal_actions(
                    ModalActionsProps {
                        id: "change-password",
                        confirm_label: t("settings:account.change").into(),
                        confirm_color: Color::Success,
                        pending,
                        confirm_disabled: pending,
                    },
                    props.on_close,
                    Rc::new(move |_window, cx| {
                        let rest = rest.clone();
                        let on_done = on_done.clone();
                        submit_form.update(cx, |form, cx| {
                            let current_password = form.value(CURRENT_PASSWORD, cx);
                            let new_password = form.value(NEW_PASSWORD, cx);
                            let confirm_new_password = form.value(CONFIRM_NEW_PASSWORD, cx);
                            form.submit(
                                async move {
                                    rest.change_password(
                                        &current_password,
                                        &new_password,
                                        &confirm_new_password,
                                    )
                                    .await
                                },
                                FormErrorMode::MergeFields,
                                on_done,
                                cx,
                            );
                        });
                    }),
                )
                .justify_end(),
            ),
    )
    .into_any_element()
}
