use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;

use crate::components::modals::change_password::{ChangePasswordProps, change_password};
use crate::components::user_settings::settings_field::{
    ActionRowProps, settings_action_row_with, settings_section,
};
use crate::components::user_settings::{SettingsToast, ToastHandler};

pub fn user_password_settings(
    rest: &RestClient,
    toast: ToastHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let open = window.use_keyed_state("change-password-open", cx, |_window, _cx| false);
    let open_state = open.clone();
    let row = settings_action_row_with(
        ActionRowProps {
            id: "account-change-password".into(),
            title: t("settings:account.password").into(),
            description: None,
            action_label: t("settings:account.changePassword").into(),
            action_color: None,
            action_disabled: false,
        },
        move |_window, cx| {
            open_state.update(cx, |open, cx| {
                *open = true;
                cx.notify();
            });
        },
        cx,
    );
    let modal = (*open.read(cx)).then(|| {
        let close_state = open.clone();
        let done_state = open.clone();
        change_password(
            ChangePasswordProps {
                rest: rest.clone(),
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |open, cx| {
                        *open = false;
                        cx.notify();
                    });
                }),
                on_done: Rc::new(move |cx| {
                    toast(
                        SettingsToast::Success(t("settings:account.changePasswordSuccess")),
                        cx,
                    );
                    done_state.update(cx, |open, cx| {
                        *open = false;
                        cx.notify();
                    });
                }),
            },
            window,
            cx,
        )
    });
    div()
        .flex()
        .flex_col()
        .child(settings_section("", vec![row], cx))
        .children(modal)
        .into_any_element()
}
