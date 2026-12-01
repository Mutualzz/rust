use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::presence::MEDIA_APPS;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::NotificationPreferencesPatch;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, Modal, ModalCloseHandler,
    PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::user_settings::pages::app::app_desktop_settings::update_store;
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsAction, NotificationsHandler, NotificationsValues, patch_toggle,
};
use crate::components::user_settings::settings_field::{
    settings_action_row_colored, settings_section, settings_toggle_row,
};
use crate::stores::app_store::AppStore;

const MUSIC_APP_MIN_WIDTH: f32 = 160.0;
const MUSIC_APP_GAP: f32 = 8.0;
const CONFIRM_WIDTH: f32 = 420.0;
const CONFIRM_MAX_WIDTH_FRACTION: f32 = 0.9;
const CONFIRM_RADIUS: f32 = 12.0;
const CONFIRM_ELEVATION: i8 = 1;
const CONFIRM_ELEVATION_EMBOSSED: i8 = 5;

#[derive(Default)]
struct ConfirmState {
    open: bool,
    pending: bool,
}

fn music_apps(disabled: &[String], cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let enabled_count = MEDIA_APPS
        .iter()
        .filter(|(_name, application_id)| !disabled.iter().any(|id| id == application_id))
        .count();
    let all_enabled = enabled_count == MEDIA_APPS.len();
    let checkboxes = MEDIA_APPS.iter().map(|(name, application_id)| {
        let application_id = *application_id;
        let is_enabled = !disabled.iter().any(|id| id == application_id);
        div().flex_1().min_w(px(MUSIC_APP_MIN_WIDTH)).child(
            Checkbox::new(
                SharedString::from(format!("music-app-{application_id}")),
                CheckboxProps {
                    size: SizeValue::Size(Size::Sm),
                    checked: is_enabled,
                    ..CheckboxProps::default()
                },
            )
            .label(*name)
            .on_change(move |checked, window, cx| {
                update_store(window, cx, |store| {
                    store.set_music_app_enabled(application_id, checked)
                });
            }),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t_args(
                            "settings:desktop.musicAppsSelected",
                            &[("selected", &enabled_count), ("total", &MEDIA_APPS.len())],
                        )),
                )
                .child(
                    Button::new(
                        "music-apps-select-all",
                        if all_enabled {
                            t("settings:desktop.selectNone")
                        } else {
                            t("settings:desktop.selectAll")
                        },
                        ButtonProps {
                            variant: Variant::Plain,
                            size: SizeValue::Size(Size::Sm),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        update_store(window, cx, |store| {
                            store.set_all_music_apps_enabled(!all_enabled)
                        });
                    }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(MUSIC_APP_GAP))
                .children(checkboxes),
        )
        .into_any_element()
}

fn music_row(store: &AppStore, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(settings_toggle_row(
            "desktop-share-music-activity",
            &t("settings:desktop.shareMusicActivity"),
            Some(&t("settings:desktop.shareMusicActivityDescription")),
            store.share_music_activity,
            |checked, window, cx| {
                update_store(window, cx, |store| {
                    store.share_music_activity = checked;
                    store.save();
                });
            },
            cx,
        ))
        .when(store.share_music_activity, |column| {
            column.child(music_apps(&store.disabled_music_apps, cx))
        })
        .into_any_element()
}

pub fn app_activity_settings(
    values: NotificationsValues,
    on_action: NotificationsHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let preferences = values.preferences;
    let confirm_state =
        window.use_keyed_state("clear-activity-history-confirm", cx, |_window, _cx| {
            ConfirmState::default()
        });
    let store = cx.global::<AppStore>();
    let open_confirm = confirm_state.clone();
    let rows = vec![
        settings_toggle_row(
            "share-activity",
            &t("settings:notifications.shareActivity"),
            Some(&t("settings:notifications.shareActivityDescription")),
            preferences.share_activity,
            patch_toggle(&on_action, |checked| NotificationPreferencesPatch {
                share_activity: Some(checked),
                ..NotificationPreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
        settings_toggle_row(
            "desktop-share-rpc-presence",
            &t("settings:desktop.shareRpcPresence"),
            Some(&t("settings:desktop.shareRpcPresenceDescription")),
            store.share_rpc_presence,
            |checked, window, cx| {
                update_store(window, cx, |store| {
                    store.share_rpc_presence = checked;
                    store.save();
                });
            },
            cx,
        )
        .into_any_element(),
        music_row(store, cx),
        settings_toggle_row(
            "share-recent-activity",
            &t("settings:notifications.shareRecentActivity"),
            Some(&t("settings:notifications.shareRecentActivityDescription")),
            preferences.share_recent_activity,
            patch_toggle(&on_action, |checked| NotificationPreferencesPatch {
                share_recent_activity: Some(checked),
                ..NotificationPreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
        settings_action_row_colored(
            "clear-recent-activity",
            &t("settings:notifications.clearRecentActivity"),
            Some(&t("settings:notifications.clearRecentActivityDescription")),
            &t("settings:notifications.clearRecentActivityAction"),
            Some(Color::Danger),
            move |_window, cx| {
                open_confirm.update(cx, |state, cx| {
                    state.open = true;
                    state.pending = false;
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element(),
    ];
    let confirm = confirm_state
        .read(cx)
        .open
        .then(|| clear_activity_confirm(confirm_state.clone(), on_action, window, cx));
    div()
        .flex()
        .flex_col()
        .child(settings_section("", rows, cx))
        .children(confirm)
        .into_any_element()
}

fn clear_activity_confirm(
    state: Entity<ConfirmState>,
    on_action: NotificationsHandler,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let pending = state.read(cx).pending;
    let width =
        CONFIRM_WIDTH.min(f32::from(window.viewport_size().width) * CONFIRM_MAX_WIDTH_FRACTION);
    let close_state = state.clone();
    let close: ModalCloseHandler = Rc::new(move |_window, cx| {
        close_state.update(cx, |state, cx| {
            state.open = false;
            cx.notify();
        });
    });
    let cancel = close.clone();
    let confirm_state = state.clone();
    Modal::new(
        "clear-activity-history",
        close,
        paper(
            PaperProps {
                elevation: paper::embossed(CONFIRM_ELEVATION_EMBOSSED, CONFIRM_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(CONFIRM_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(t("settings:notifications.clearRecentActivity")),
        )
        .child(
            div()
                .mb(theme_spacing(2.5))
                .child(t("settings:notifications.clearRecentActivityDescription")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "clear-activity-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        "clear-activity-confirm",
                        t("settings:notifications.clearRecentActivityAction"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        confirm_state.update(cx, |state, cx| {
                            state.pending = true;
                            cx.notify();
                        });
                        let done_state = confirm_state.clone();
                        on_action(
                            NotificationsAction::ClearActivityHistory(Box::new(
                                move |succeeded, cx| {
                                    done_state.update(cx, |state, cx| {
                                        state.pending = false;
                                        if succeeded {
                                            state.open = false;
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                            cx,
                        );
                    }),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
