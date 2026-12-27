use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, Window};
use mutualzz_ui::{Modal, ModalCloseHandler};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};

pub type ConfirmHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct LogoutOtherSessionsConfirmProps {
    pub pending: bool,
    pub on_close: ModalCloseHandler,
    pub on_confirm: ConfirmHandler,
}

pub fn logout_other_sessions_confirm(
    props: LogoutOtherSessionsConfirmProps,
    window: &Window,
    cx: &App,
) -> Modal {
    confirm_dialog(
        ConfirmDialogProps {
            id: "logout-other-sessions",
            title: t("settings:account.logoutOtherSessions").into(),
            body: t("settings:account.logoutOtherSessionsConfirm").into(),
            confirm_label: t("settings:account.logoutOtherSessions").into(),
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
