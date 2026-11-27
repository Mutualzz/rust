use mutualzz_i18n::t;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{IDLE_THRESHOLD_OPTIONS, NotificationPreferences};
use mutualzz_protocol::NotificationPreferencesPatch;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Modal, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_action_row_colored, settings_section_described, settings_toggle_row,
    settings_toggle_row_with,
};
use crate::stores::app_store::SOUND_TOGGLES;

const CONFIRM_WIDTH: f32 = 420.0;
const CONFIRM_MAX_WIDTH_FRACTION: f32 = 0.9;
const CONFIRM_RADIUS: f32 = 12.0;
const CONFIRM_ELEVATION: i8 = 1;
const CONFIRM_ELEVATION_EMBOSSED: i8 = 5;

pub type ClearActivityDone = Box<dyn FnOnce(bool, &mut App)>;

pub enum NotificationsAction {
    Patch(NotificationPreferencesPatch),
    SetDesktopNotifications(bool),
    SetSoundsEnabled(bool),
    SetSoundToggle(&'static str, bool),
    PreviewSound(&'static str),
    SetIdleThreshold(u64),
    ClearActivityHistory(ClearActivityDone),
}

pub type NotificationsHandler = Rc<dyn Fn(NotificationsAction, &mut App)>;

#[derive(Clone)]
pub struct NotificationsValues {
    pub preferences: NotificationPreferences,
    pub desktop_notifications_enabled: bool,
    pub sounds_enabled: bool,
    pub sound_toggles: BTreeMap<String, bool>,
    pub idle_threshold_ms: u64,
}

pub struct NotificationsProps {
    pub values: NotificationsValues,
    pub on_action: NotificationsHandler,
}

#[derive(Default)]
struct ConfirmState {
    open: bool,
    pending: bool,
}

fn patch_toggle(
    on_action: &NotificationsHandler,
    build: fn(bool) -> NotificationPreferencesPatch,
) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let on_action = on_action.clone();
    move |checked, _window, cx| on_action(NotificationsAction::Patch(build(checked)), cx)
}

pub fn app_notifications_settings(
    props: NotificationsProps,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let values = props.values;
    let on_action = props.on_action;
    let preferences = values.preferences;
    let muted = cx.theme().typography.colors.muted;
    let confirm_state =
        window.use_keyed_state("clear-activity-history-confirm", cx, |_window, _cx| {
            ConfirmState::default()
        });

    let desktop_rows = vec![{
        let on_action = on_action.clone();
        settings_toggle_row(
            "desktop-notifications",
            &t("settings:notifications.desktopEnable"),
            None,
            values.desktop_notifications_enabled,
            move |checked, _window, cx| {
                on_action(NotificationsAction::SetDesktopNotifications(checked), cx)
            },
            cx,
        )
        .into_any_element()
    }];

    let push_rows = vec![
        settings_toggle_row(
            "push-enabled",
            &t("settings:notifications.enablePush"),
            None,
            preferences.push_enabled,
            patch_toggle(&on_action, |checked| NotificationPreferencesPatch {
                push_enabled: Some(checked),
                ..NotificationPreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
        settings_toggle_row_with(
            "push-direct-messages",
            ToggleRowProps {
                title: t("settings:notifications.directMessages").into(),
                description: Some(t("settings:notifications.directMessagesDescription").into()),
                checked: preferences.push_direct_messages,
                disabled: !preferences.push_enabled,
                before_switch: None,
                description_danger: None,
            },
            patch_toggle(&on_action, |checked| NotificationPreferencesPatch {
                push_direct_messages: Some(checked),
                ..NotificationPreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
        settings_toggle_row_with(
            "push-mentions",
            ToggleRowProps {
                title: t("common:notifications.mentions").into(),
                description: Some(t("settings:notifications.mentionsDescription").into()),
                checked: preferences.push_mentions,
                disabled: !preferences.push_enabled,
                before_switch: None,
                description_danger: None,
            },
            patch_toggle(&on_action, |checked| NotificationPreferencesPatch {
                push_mentions: Some(checked),
                ..NotificationPreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
    ];

    let mut sound_rows: Vec<AnyElement> = vec![{
        let on_action = on_action.clone();
        settings_toggle_row(
            "sounds-enabled",
            &t("settings:notifications.soundsEnable"),
            None,
            values.sounds_enabled,
            move |checked, _window, cx| {
                on_action(NotificationsAction::SetSoundsEnabled(checked), cx)
            },
            cx,
        )
        .into_any_element()
    }];
    for (toggle_id, title) in SOUND_TOGGLES {
        let preview_action = on_action.clone();
        let toggle_action = on_action.clone();
        let preview = IconButton::new(
            format!("sound-preview-{toggle_id}"),
            Icon::new(IconName::SpeakerHigh).weight(Weight::Fill),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Plain,
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, _window, cx| {
            preview_action(NotificationsAction::PreviewSound(toggle_id), cx)
        });
        sound_rows.push(
            settings_toggle_row_with(
                format!("sound-toggle-{toggle_id}"),
                ToggleRowProps {
                    title: t(title).into(),
                    description: None,
                    checked: values.sound_toggles.get(toggle_id).copied().unwrap_or(true),
                    disabled: !values.sounds_enabled,
                    before_switch: Some(preview.into_any_element()),
                    description_danger: None,
                },
                move |checked, _window, cx| {
                    toggle_action(NotificationsAction::SetSoundToggle(toggle_id, checked), cx)
                },
                cx,
            )
            .into_any_element(),
        );
    }
    sound_rows.push(
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("settings:notifications.soundsDndNote"))
            .into_any_element(),
    );

    let open_confirm = confirm_state.clone();
    let idle_select = {
        let on_action = on_action.clone();
        let current = IDLE_THRESHOLD_OPTIONS
            .iter()
            .find(|(milliseconds, _)| *milliseconds == values.idle_threshold_ms)
            .map_or(IDLE_THRESHOLD_OPTIONS[1].0, |(milliseconds, _)| {
                *milliseconds
            });
        let options: Vec<(String, gpui::SharedString)> = IDLE_THRESHOLD_OPTIONS
            .iter()
            .map(|(milliseconds, label)| (milliseconds.to_string(), (*label).into()))
            .collect();
        crate::components::user_settings::settings_field::settings_select_field_owned(
            "idle-threshold",
            &t("settings:notifications.idleTimeout"),
            Some(&t("settings:notifications.idleTimeoutDescription")),
            current.to_string(),
            options,
            move |value, _window, cx| {
                if let Ok(milliseconds) = value.parse::<u64>() {
                    on_action(NotificationsAction::SetIdleThreshold(milliseconds), cx);
                }
            },
            cx,
        )
        .into_any_element()
    };
    let presence_rows = vec![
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
        idle_select,
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("settings:notifications.dndSuppressNote"))
            .into_any_element(),
    ];

    let confirm_modal = confirm_state
        .read(cx)
        .open
        .then(|| clear_activity_confirm(confirm_state.clone(), on_action.clone(), window, cx));

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .child(settings_section_described(
            &t("settings:notifications.desktopTitle"),
            Some(&t("settings:notifications.desktopDescription")),
            desktop_rows,
            cx,
        ))
        .child(settings_section_described(
            &t("settings:notifications.pushTitle"),
            Some(&t("settings:notifications.pushDescriptionDesktop")),
            push_rows,
            cx,
        ))
        .child(settings_section_described(
            &t("settings:notifications.soundsTitle"),
            Some(&t("settings:notifications.soundsDescription")),
            sound_rows,
            cx,
        ))
        .child(settings_section_described(
            &t("settings:notifications.presenceTitle"),
            None,
            presence_rows,
            cx,
        ))
        .children(confirm_modal)
}

fn clear_activity_confirm(
    state: gpui::Entity<ConfirmState>,
    on_action: NotificationsHandler,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let pending = state.read(cx).pending;
    let width =
        CONFIRM_WIDTH.min(f32::from(window.viewport_size().width) * CONFIRM_MAX_WIDTH_FRACTION);
    let close_state = state.clone();
    let close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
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
}
