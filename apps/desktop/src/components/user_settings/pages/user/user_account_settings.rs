use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, Entity, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::account::mask_email;
use mutualzz_protocol::{USER_FLAG_VERIFIED, User};
use mutualzz_ui::{ActiveTheme, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, contrast_color, theme_spacing};

use crate::components::modals::delete_account::{DeleteAccountProps, delete_account};
use crate::components::modals::email_change::{EmailChangeProps, email_change};
use crate::components::modals::email_verify_code::{EmailVerifyCodeProps, email_verify_code};
use crate::components::modals::modal_form::FormDone;
use crate::components::modals::username_change::{UsernameChangeProps, username_change};

use crate::components::settings::SettingsAction;
use crate::components::settings::state::{SettingsState, navigate};
use crate::components::user_settings::settings_field::{
    ActionRowDescription, ActionRowProps, settings_action_row_with, settings_section,
};
const VERIFY_PADDING_X: f32 = 8.0;
const VERIFY_PADDING_Y: f32 = 2.0;
const VERIFY_RADIUS: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AccountModal {
    EmailVerification,
    EmailChange,
    Username,
    DeleteAccount,
}

pub struct AccountSettingsState {
    hide_email: bool,
    sending_code: bool,
    confirming_email: bool,
    open_modal: Option<AccountModal>,
}

impl AccountSettingsState {
    fn open(&mut self, modal: AccountModal, cx: &mut Context<Self>) {
        self.open_modal = Some(modal);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open_modal = None;
        cx.notify();
    }

    fn send_email_verification(&mut self, rest: RestClient, cx: &mut Context<Self>) {
        self.sending_code = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move { rest.send_email_code().await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.sending_code = false;
                if result.is_ok() {
                    state.open_modal = Some(AccountModal::EmailVerification);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn send_confirm_email(&mut self, rest: RestClient, verified: bool, cx: &mut Context<Self>) {
        if !verified {
            self.open(AccountModal::EmailChange, cx);
            return;
        }
        self.confirming_email = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move { rest.confirm_email().await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.confirming_email = false;
                if result.is_ok() {
                    state.open_modal = Some(AccountModal::EmailChange);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub struct AccountProps {
    pub account: User,
    pub rest: RestClient,
    pub settings: Entity<SettingsState>,
    pub on_log_out: SettingsAction,
    pub on_run_setup: SettingsAction,
}

fn email_description(
    account: &User,
    hide_email: bool,
    sending_code: bool,
    state: &Entity<AccountSettingsState>,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let verified = account.has_flag(USER_FLAG_VERIFIED);
    let email = account.email.clone().unwrap_or_default();
    let shown_email = if hide_email && verified {
        mask_email(&email)
    } else {
        email
    };
    let link = if verified {
        let toggle_state = state.clone();
        let info = theme.colors.info;
        div()
            .id("account-email-toggle")
            .typography(TypographyLevel::BodyXs)
            .text_color(info)
            .cursor_pointer()
            .hover(|link| link.underline())
            .on_click(move |_event, _window, cx| {
                toggle_state.update(cx, |state, cx| {
                    state.hide_email = !state.hide_email;
                    cx.notify();
                });
            })
            .child(if hide_email {
                t("settings:account.show")
            } else {
                t("settings:account.hide")
            })
            .into_any_element()
    } else {
        let verify_state = state.clone();
        let rest = rest.clone();
        let success = theme.colors.success;
        div()
            .id("account-email-verify")
            .typography(TypographyLevel::BodyXs)
            .px(px(VERIFY_PADDING_X))
            .py(px(VERIFY_PADDING_Y))
            .rounded(px(VERIFY_RADIUS))
            .bg(success)
            .text_color(contrast_color(theme, success))
            .when(sending_code, |link| link.opacity(0.5))
            .when(!sending_code, |link| {
                link.cursor_pointer().on_click(move |_event, _window, cx| {
                    let rest = rest.clone();
                    verify_state.update(cx, |state, cx| state.send_email_verification(rest, cx));
                })
            })
            .child(t("settings:account.verify"))
            .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .when(!verified, |description| {
            description.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(theme.colors.danger)
                    .child(t("settings:account.unverified")),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(div().typography(TypographyLevel::BodySm).child(shown_email))
                .child(link),
        )
        .into_any_element()
}

pub fn user_account_settings(props: AccountProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("account-settings-state", cx, |_window, _cx| {
        AccountSettingsState {
            hide_email: true,
            sending_code: false,
            confirming_email: false,
            open_modal: None,
        }
    });
    let AccountProps {
        account,
        rest,
        settings,
        on_log_out,
        on_run_setup,
    } = props;
    let snapshot = state.read(cx);
    let hide_email = snapshot.hide_email;
    let sending_code = snapshot.sending_code;
    let confirming_email = snapshot.confirming_email;
    let open_modal = snapshot.open_modal;
    let verified = account.has_flag(USER_FLAG_VERIFIED);
    let display_name_row = settings_action_row_with(
        ActionRowProps {
            id: "account-edit-display-name".into(),
            title: t("settings:account.displayName").into(),
            description: Some(ActionRowDescription::Text(
                account
                    .global_name
                    .clone()
                    .unwrap_or_else(|| t("settings:account.notSet").to_owned())
                    .into(),
            )),
            action_label: t("settings:account.edit").into(),
            action_color: None,
            action_disabled: false,
        },
        move |window, cx| navigate(&settings, "profile/page", window, cx),
        cx,
    );
    let username_state = state.clone();
    let username_row = settings_action_row_with(
        ActionRowProps {
            id: "account-edit-username".into(),
            title: t("settings:account.username").into(),
            description: Some(ActionRowDescription::Text(account.username.clone().into())),
            action_label: t("settings:account.edit").into(),
            action_color: None,
            action_disabled: false,
        },
        move |_window, cx| {
            username_state.update(cx, |state, cx| state.open(AccountModal::Username, cx));
        },
        cx,
    );
    let email_state = state.clone();
    let email_rest = rest.clone();
    let email_row = settings_action_row_with(
        ActionRowProps {
            id: "account-edit-email".into(),
            title: t("settings:account.email").into(),
            description: Some(ActionRowDescription::Element(email_description(
                &account,
                hide_email,
                sending_code,
                &state,
                &rest,
                cx,
            ))),
            action_label: t("settings:account.edit").into(),
            action_color: None,
            action_disabled: confirming_email,
        },
        move |_window, cx| {
            let rest = email_rest.clone();
            email_state.update(cx, |state, cx| state.send_confirm_email(rest, verified, cx));
        },
        cx,
    );
    let setup = settings_section(
        "",
        vec![settings_action_row_with(
            ActionRowProps {
                id: "account-run-setup".into(),
                title: t("settings:onboarding.runAgain").into(),
                description: Some(ActionRowDescription::Text(
                    t("settings:onboarding.runAgainHint").into(),
                )),
                action_label: t("settings:onboarding.runAgainAction").into(),
                action_color: None,
                action_disabled: false,
            },
            move |window, cx| on_run_setup(window, cx),
            cx,
        )],
        cx,
    );
    let delete_state = state.clone();
    let danger_zone = settings_section(
        &t("settings:account.dangerZone"),
        vec![settings_action_row_with(
            ActionRowProps {
                id: "account-delete".into(),
                title: t("settings:account.deleteAccount").into(),
                description: Some(ActionRowDescription::Text(
                    t("settings:account.dangerZoneDescription").into(),
                )),
                action_label: t("settings:account.deleteAccount").into(),
                action_color: Some(Color::Danger),
                action_disabled: false,
            },
            move |_window, cx| {
                delete_state.update(cx, |state, cx| state.open(AccountModal::DeleteAccount, cx));
            },
            cx,
        )],
        cx,
    );
    let close_state = state.clone();
    let on_close: ModalCloseHandler = Rc::new(move |_window, cx| {
        close_state.update(cx, |state, cx| state.close(cx));
    });
    let done_state = state.clone();
    let close_on_done: FormDone = Rc::new(move |cx| {
        done_state.update(cx, |state, cx| state.close(cx));
    });
    let window_handle = window.window_handle();
    let modal = open_modal.map(|modal| match modal {
        AccountModal::Username => username_change(
            UsernameChangeProps {
                rest: rest.clone(),
                on_close: on_close.clone(),
                on_done: close_on_done.clone(),
            },
            window,
            cx,
        ),
        AccountModal::EmailVerification => email_verify_code(
            EmailVerifyCodeProps {
                rest: rest.clone(),
                on_close: on_close.clone(),
                on_done: close_on_done.clone(),
            },
            window,
            cx,
        ),
        AccountModal::EmailChange => email_change(
            EmailChangeProps {
                rest: rest.clone(),
                needs_code: verified,
                on_close: on_close.clone(),
                on_done: close_on_done.clone(),
            },
            window,
            cx,
        ),
        AccountModal::DeleteAccount => {
            let close = close_on_done.clone();
            let log_out = on_log_out.clone();
            delete_account(
                DeleteAccountProps {
                    rest: rest.clone(),
                    username: account.username.clone(),
                    on_close: on_close.clone(),
                    on_done: Rc::new(move |cx| {
                        close(cx);
                        let log_out = log_out.clone();
                        let _ = window_handle.update(cx, move |_view, window, cx| {
                            log_out(window, cx);
                        });
                    }),
                },
                window,
                cx,
            )
        }
    });

    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(theme_spacing(2.5))
        .child(settings_section(
            "",
            vec![display_name_row, username_row, email_row],
            cx,
        ))
        .child(setup)
        .child(danger_zone)
        .children(modal)
        .into_any_element()
}
