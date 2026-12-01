use mutualzz_i18n::t;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::NotificationPreferences;
use mutualzz_protocol::NotificationPreferencesPatch;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_section_described, settings_toggle_row,
    settings_toggle_row_with,
};
use crate::stores::app_store::SOUND_TOGGLES;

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NotificationsSection {
    Alerts,
    Sounds,
}

pub struct NotificationsProps {
    pub section: NotificationsSection,
    pub values: NotificationsValues,
    pub on_action: NotificationsHandler,
}

pub fn patch_toggle(
    on_action: &NotificationsHandler,
    build: fn(bool) -> NotificationPreferencesPatch,
) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let on_action = on_action.clone();
    move |checked, _window, cx| on_action(NotificationsAction::Patch(build(checked)), cx)
}

pub fn app_notifications_settings(props: NotificationsProps, cx: &App) -> AnyElement {
    match props.section {
        NotificationsSection::Alerts => alerts_section(props.values, props.on_action, cx),
        NotificationsSection::Sounds => sounds_section(props.values, props.on_action, cx),
    }
}

fn alerts_section(
    values: NotificationsValues,
    on_action: NotificationsHandler,
    cx: &App,
) -> AnyElement {
    let preferences = values.preferences;
    let muted = cx.theme().typography.colors.muted;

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

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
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
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:notifications.dndSuppressNote")),
        )
        .into_any_element()
}

fn sounds_section(
    values: NotificationsValues,
    on_action: NotificationsHandler,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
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
        .aria_label(t("settings:notifications.soundsPreview"))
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

    settings_section("", sound_rows, cx).into_any_element()
}
