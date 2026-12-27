use gpui::{App, Window};
use mutualzz_i18n::t;
use mutualzz_ui::{Modal, ModalCloseHandler};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::modals::logout_other_sessions_confirm::ConfirmHandler;

pub struct SwitchRuntimeConfirmProps {
    pub on_close: ModalCloseHandler,
    pub on_confirm: ConfirmHandler,
}

pub fn switch_runtime_confirm(
    props: SwitchRuntimeConfirmProps,
    window: &Window,
    cx: &App,
) -> Modal {
    confirm_dialog(
        ConfirmDialogProps {
            id: "switch-runtime",
            title: t("settings:desktop.classicRuntimeConfirmTitle").into(),
            body: t("settings:desktop.classicRuntimeConfirmBody").into(),
            confirm_label: t("settings:desktop.newRuntimeConfirm").into(),
            cancel_label: t("common:cancel").into(),
            pending: false,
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
