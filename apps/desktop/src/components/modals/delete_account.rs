use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_ui::{ActiveTheme, InputType, Modal, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{
    FormDone, FormErrorMode, ModalActionsProps, ModalFormState, modal_actions, modal_card,
    modal_title,
};

const CONFIRM_USERNAME: usize = 0;
const PASSWORD: usize = 1;

pub struct DeleteAccountProps {
    pub rest: RestClient,
    pub username: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

pub fn delete_account(props: DeleteAccountProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let form = window.use_keyed_state("delete-account-form", cx, |_window, cx| {
        ModalFormState::new(&[InputType::Text, InputType::Password], cx)
    });
    let danger = cx.theme().colors.danger;
    let state = form.read(cx);
    let pending = state.pending;
    let confirm_username = state.value(CONFIRM_USERNAME, cx).trim().to_lowercase();
    let can_delete = confirm_username == props.username && !state.value(PASSWORD, cx).is_empty();
    let error = state.error.clone();
    let username_field = input_with_label(
        InputWithLabelProps {
            id: "delete-account-username".into(),
            label: t_args(
                "settings:account.typeUsernameToConfirm",
                &[("username", &props.username)],
            )
            .into(),
            description: None,
            required: true,
            api_error: None,
            disabled: false,
            end_decorator: None,
        },
        &state.inputs[CONFIRM_USERNAME],
        window,
        cx,
    );
    let password_field = input_with_label(
        InputWithLabelProps {
            id: "delete-account-password".into(),
            label: t("settings:account.password").into(),
            description: None,
            required: true,
            api_error: None,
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
        "delete-account",
        props.on_close.clone(),
        modal_card(true, window, cx)
            .child(modal_title(t("settings:account.deleteAccount"), Some(danger)))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:account.deleteAccountConfirm")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(5.0))
                    .child(username_field)
                    .child(password_field)
                    .children(error.map(|error| {
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error)
                    })),
            )
            .child(
                modal_actions(
                    ModalActionsProps {
                        id: "delete-account",
                        confirm_label: if pending {
                            t("settings:account.deleting").into()
                        } else {
                            t("settings:account.deleteAccountAction").into()
                        },
                        confirm_color: Color::Danger,
                        pending,
                        confirm_disabled: !can_delete || pending,
                    },
                    props.on_close,
                    Rc::new(move |_window, cx| {
                        let rest = rest.clone();
                        let on_done = on_done.clone();
                        submit_form.update(cx, |form, cx| {
                            let confirm_username =
                                form.value(CONFIRM_USERNAME, cx).trim().to_lowercase();
                            let password = form.value(PASSWORD, cx);
                            form.submit(
                                async move { rest.delete_account(&confirm_username, &password).await },
                                FormErrorMode::Message,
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
