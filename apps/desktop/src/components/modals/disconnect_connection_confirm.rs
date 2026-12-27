use gpui::{App, SharedString, Window};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{Modal, ModalCloseHandler};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::modals::logout_other_sessions_confirm::ConfirmHandler;

pub struct DisconnectConnectionConfirmProps {
    pub name: SharedString,
    pub pending: bool,
    pub on_close: ModalCloseHandler,
    pub on_confirm: ConfirmHandler,
}

pub fn disconnect_connection_confirm(
    props: DisconnectConnectionConfirmProps,
    window: &Window,
    cx: &App,
) -> Modal {
    let name = props.name;
    confirm_dialog(
        ConfirmDialogProps {
            id: "disconnect-connection",
            title: t_args(
                "settings:connections.disconnectConfirm.title",
                &[("name", &name)],
            )
            .into(),
            body: t_args(
                "settings:connections.disconnectConfirm.body",
                &[("name", &name)],
            )
            .into(),
            confirm_label: t("settings:connections.disconnectConfirm.confirm").into(),
            cancel_label: t("common:cancel").into(),
            pending: props.pending,
            body_opacity: 1.0,
            confirm_color: mutualzz_ui_core::Color::Danger,
            confirm_loading: false,
            on_close: props.on_close,
            on_confirm: props.on_confirm,
        },
        window,
        cx,
    )
}
