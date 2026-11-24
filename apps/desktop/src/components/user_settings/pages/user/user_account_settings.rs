use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::account::mask_email;
use mutualzz_protocol::{USER_FLAG_VERIFIED, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, ModalCloseHandler, PaperProps, PaperVariant,
    StyledTypography, Surface, SurfaceLayers, paper as ui_paper, surface,
};
use mutualzz_ui_core::{
    Color, ColorValue, ResolvedColorLike, TypographyLevel, contrast_color,
    dynamic_elevation_color_like, parse_css_color, theme_spacing,
};

use crate::components::modals::change_password::{ChangePasswordProps, change_password};
use crate::components::modals::delete_account::{DeleteAccountProps, delete_account};
use crate::components::modals::email_change::{EmailChangeProps, email_change};
use crate::components::modals::email_verify_code::{EmailVerifyCodeProps, email_verify_code};
use crate::components::modals::modal_form::FormDone;
use crate::components::modals::username_change::{UsernameChangeProps, username_change};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};
use crate::components::user_settings::settings_field::{
    ActionRowDescription, ActionRowProps, settings_action_row_with,
};
use crate::components::user_settings::user_settings_sidebar::SettingsAction;
use crate::components::user_settings::{SettingsToast, ToastHandler, UserSettingsPage};

const CARD_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 72.0;
const AVATAR_TOP: f32 = 20.0;
const AVATAR_LEFT: f32 = 2.5;
const NAME_MARGIN_LEFT: f32 = 22.5;
const SUNKEN_ELEVATION: i8 = -2;
const VERIFY_PADDING_X: f32 = 8.0;
const VERIFY_PADDING_Y: f32 = 2.0;
const VERIFY_RADIUS: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AccountModal {
    EmailVerification,
    EmailChange,
    Username,
    Password,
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
    pub status: String,
    pub rest: RestClient,
    pub toast: ToastHandler,
    pub page_state: Entity<UserSettingsPage>,
    pub on_log_out: SettingsAction,
    pub on_open_studio:
        crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio,
}

fn sunken_panel(cx: &App) -> Surface {
    let lowered =
        dynamic_elevation_color_like(cx.theme().colors.surface.resolve(), SUNKEN_ELEVATION);
    let (background, gradient) = match lowered {
        ResolvedColorLike::Solid(color) => (Some(color), None),
        ResolvedColorLike::Gradient(gradient) => (None, Some(gradient)),
    };
    surface(
        div().flex(),
        SurfaceLayers {
            shadow: None,
            background,
            gradient,
            ..SurfaceLayers::default()
        },
    )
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
        status,
        rest,
        toast,
        page_state,
        on_log_out,
        on_open_studio,
    } = props;
    let snapshot = state.read(cx);
    let hide_email = snapshot.hide_email;
    let sending_code = snapshot.sending_code;
    let confirming_email = snapshot.confirming_email;
    let open_modal = snapshot.open_modal;
    let theme = cx.theme().clone();
    let verified = account.has_flag(USER_FLAG_VERIFIED);
    let accent = account.accent_color.as_deref().and_then(parse_css_color);

    let banner = ui_paper(
        PaperProps {
            variant: PaperVariant::Solid,
            color: accent.map_or(ColorValue::Theme(Color::Neutral), ColorValue::Custom),
            ..PaperProps::default()
        },
        cx,
    )
    .relative()
    .w_full()
    .py(theme_spacing(12.5))
    .rounded(px(CARD_RADIUS))
    .child(
        div()
            .absolute()
            .top(theme_spacing(AVATAR_TOP))
            .left(theme_spacing(AVATAR_LEFT))
            .child(user_avatar_with_badge(
                Some(&account),
                &rest,
                AVATAR_SIZE,
                false,
                AvatarBadge {
                    status: &status,
                    cut_color: theme.colors.surface.solid(),
                    show_offline: false,
                },
                cx,
            )),
    );

    let profile_state = page_state.clone();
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
        move |_window, cx| {
            profile_state.update(cx, |page, cx| {
                *page = UserSettingsPage::Profile;
                cx.notify();
            });
        },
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
    let password_state = state.clone();
    let password_row = settings_action_row_with(
        ActionRowProps {
            id: "account-change-password".into(),
            title: t("settings:account.password").into(),
            description: None,
            action_label: t("settings:account.changePassword").into(),
            action_color: None,
            action_disabled: false,
        },
        move |_window, cx| {
            password_state.update(cx, |state, cx| state.open(AccountModal::Password, cx));
        },
        cx,
    );

    let delete_state = state.clone();
    let danger_zone = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .mt(theme_spacing(5.0))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.colors.danger)
                .child(t("settings:account.dangerZone")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .child(t("settings:account.dangerZoneDescription")),
        )
        .child(
            div().flex().child(
                Button::new(
                    "account-delete",
                    t("settings:account.deleteAccount"),
                    ButtonProps {
                        color: Color::Danger.into(),
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    delete_state
                        .update(cx, |state, cx| state.open(AccountModal::DeleteAccount, cx));
                }),
            ),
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
        AccountModal::Password => {
            let close = close_on_done.clone();
            let toast = toast.clone();
            change_password(
                ChangePasswordProps {
                    rest: rest.clone(),
                    on_close: on_close.clone(),
                    on_done: Rc::new(move |cx| {
                        toast(
                            SettingsToast::Success(
                                t("settings:account.changePasswordSuccess").to_owned(),
                            ),
                            cx,
                        );
                        close(cx);
                    }),
                },
                window,
                cx,
            )
        }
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
        .mx(theme_spacing(20.0))
        .gap(theme_spacing(2.5))
        .child(
            ui_paper(PaperProps::default(), cx)
                .flex_col()
                .my(theme_spacing(10.0))
                .rounded(px(CARD_RADIUS))
                .child(banner)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .my(theme_spacing(2.5))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .w_full()
                                .pr(theme_spacing(2.5))
                                .child(
                                    div()
                                        .typography(TypographyLevel::TitleMd)
                                        .ml(theme_spacing(NAME_MARGIN_LEFT))
                                        .child(SharedString::from(
                                            account.display_name().to_owned(),
                                        )),
                                )
                                .child(
                                    Button::new(
                                        "account-edit-avatar",
                                        t("settings:account.editAvatar"),
                                        ButtonProps::default(),
                                    )
                                    .on_click(
                                        move |_event, window, cx| {
                                            on_open_studio(
                                                mutualzz_client::avatar::AvatarEditorMethod::Upload,
                                                window,
                                                cx,
                                            )
                                        },
                                    ),
                                ),
                        )
                        .child(
                            sunken_panel(cx)
                                .flex_col()
                                .gap(theme_spacing(5.0))
                                .p(theme_spacing(2.0))
                                .m(theme_spacing(7.5))
                                .rounded(px(CARD_RADIUS))
                                .child(display_name_row)
                                .child(username_row)
                                .child(email_row),
                        ),
                ),
        )
        .child(password_row)
        .child(danger_zone)
        .children(modal)
        .into_any_element()
}
