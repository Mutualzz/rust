use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::keyboard_shortcuts::{current_platform, format_for_display};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledNumerals, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::global_keyboard_shortcuts::{
    KeybindRecorder, cancel_recording, start_overlay_recording,
};
use crate::components::user_settings::settings_field::{
    SliderFieldProps, settings_action_row, settings_section, settings_select_field_owned,
    settings_slider_field, settings_toggle_row,
};
use crate::main_process::overlay;
use crate::overlay::types::{
    DEFAULT_OVERLAY_HOTKEY, OverlayChoice, OverlaySettings, OverlayToastFilter,
};
use crate::stores::app_store::AppStore;

const VALUE_MIN_WIDTH: f32 = 96.0;
const SLIDER_COMMIT_DEBOUNCE: Duration = Duration::from_millis(300);
const MIN_OPACITY_PERCENT: f32 = 20.0;
const MAX_OPACITY_PERCENT: f32 = 100.0;
const OPACITY_STEP_PERCENT: f32 = 5.0;
const SECTION_GAP: f32 = 7.5;

fn update_overlay_settings(
    window: &mut Window,
    cx: &mut App,
    change: impl FnOnce(&mut OverlaySettings),
) {
    cx.update_global::<AppStore, _>(|store, _cx| store.update_overlay_settings(change));
    overlay::sync_settings(cx);
    window.refresh();
}

fn format_percent(value: f32) -> String {
    format!("{}%", value.round() as i32)
}

fn overlay_hotkey_row(settings: &OverlaySettings, cx: &App) -> AnyElement {
    let theme = cx.theme().clone();
    let is_recording = cx
        .try_global::<KeybindRecorder>()
        .is_some_and(|recorder| recorder.recording_overlay);
    let is_customized = settings.hotkey != DEFAULT_OVERLAY_HOTKEY;
    let value = if is_recording {
        t("settings:keybinds.pressKey").to_owned()
    } else if settings.hotkey.trim().is_empty() {
        t("settings:keybinds.disabled").to_owned()
    } else {
        format_for_display(&settings.hotkey, current_platform())
    };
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
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::BOLD)
                                .child(t("settings:overlay.hotkey")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(theme.typography.colors.muted)
                                .child(t("settings:overlay.hotkeyDescription")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(if is_recording {
                                    theme.typography.colors.primary
                                } else {
                                    theme.typography.colors.muted
                                })
                                .min_w(px(VALUE_MIN_WIDTH))
                                .text_right()
                                .tabular_numbers()
                                .child(value),
                        )
                        .child(
                            Button::new(
                                "overlay-hotkey-edit",
                                if is_recording {
                                    t("settings:keybinds.cancel")
                                } else {
                                    t("settings:keybinds.edit")
                                },
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: if is_recording {
                                        Variant::Solid
                                    } else {
                                        Variant::Soft
                                    },
                                    color: if is_recording {
                                        Color::Primary.into()
                                    } else {
                                        Color::Neutral.into()
                                    },
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                if is_recording {
                                    cancel_recording(cx);
                                } else {
                                    start_overlay_recording(cx);
                                }
                            }),
                        )
                        .when(is_customized && !is_recording, |row| {
                            row.child(
                                Button::new(
                                    "overlay-hotkey-reset",
                                    t("settings:keybinds.reset"),
                                    ButtonProps {
                                        size: SizeValue::Size(Size::Sm),
                                        variant: Variant::Plain,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(|_event, window, cx| {
                                    update_overlay_settings(window, cx, |settings| {
                                        settings.hotkey = DEFAULT_OVERLAY_HOTKEY.to_owned()
                                    });
                                }),
                            )
                        }),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(theme.typography.colors.muted)
                .child(t("settings:keybinds.clearHint")),
        )
        .into_any_element()
}

fn overlay_choice_field<Choice: OverlayChoice>(
    id: &'static str,
    title_key: &str,
    current: Choice,
    apply: fn(&mut OverlaySettings, Choice),
    cx: &App,
) -> AnyElement {
    let options = Choice::ALL
        .iter()
        .map(|choice| {
            (
                choice.storage_key().to_owned(),
                SharedString::from(t(&choice.label_key())),
            )
        })
        .collect();
    settings_select_field_owned(
        id,
        &t(title_key),
        None,
        current.storage_key().to_owned(),
        options,
        move |value, window, cx| {
            if let Some(choice) = Choice::from_storage_key(&value) {
                update_overlay_settings(window, cx, |settings| apply(settings, choice));
            }
        },
        cx,
    )
    .into_any_element()
}

pub fn app_overlay_settings(window: &mut Window, cx: &mut App) -> AnyElement {
    if !overlay::is_supported() {
        return div().into_any_element();
    }
    let settings = cx.global::<AppStore>().overlay_settings.clone();
    let opacity_slider = settings_slider_field(
        "overlay-opacity",
        SliderFieldProps {
            title: t("settings:overlay.opacity").into(),
            description: None,
            value: (settings.clamped_opacity() * 100.0).round(),
            min: MIN_OPACITY_PERCENT,
            max: MAX_OPACITY_PERCENT,
            step: OPACITY_STEP_PERCENT,
            format_value: format_percent,
            commit_debounce: SLIDER_COMMIT_DEBOUNCE,
            on_change: Rc::new(|value, cx| {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.update_overlay_settings(|settings| settings.opacity = value / 100.0)
                });
                overlay::sync_settings(cx);
                cx.refresh_windows();
            }),
        },
        window,
        cx,
    )
    .into_any_element();
    let toast_options = OverlayToastFilter::ALL
        .into_iter()
        .map(|filter| {
            (
                filter.storage_key().to_owned(),
                SharedString::from(t(filter.label_key())),
            )
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(SECTION_GAP))
        .child(settings_section(
            "",
            vec![
                settings_toggle_row(
                    "overlay-enabled",
                    &t("settings:overlay.enable"),
                    Some(&t("settings:overlay.enableDescription")),
                    settings.enabled,
                    |checked, window, cx| {
                        update_overlay_settings(window, cx, |settings| settings.enabled = checked);
                    },
                    cx,
                )
                .into_any_element(),
            ],
            cx,
        ))
        .child(settings_section(
            "",
            vec![
                overlay_hotkey_row(&settings, cx),
                opacity_slider,
                settings_select_field_owned(
                    "overlay-toasts",
                    &t("settings:overlay.toasts"),
                    Some(&t("settings:overlay.toastsDescription")),
                    settings.toasts.storage_key().to_owned(),
                    toast_options,
                    |value, window, cx| {
                        if let Some(filter) = OverlayToastFilter::from_storage_key(&value) {
                            update_overlay_settings(window, cx, |settings| {
                                settings.toasts = filter
                            });
                        }
                    },
                    cx,
                )
                .into_any_element(),
                settings_toggle_row(
                    "overlay-voice-activity",
                    &t("settings:overlay.voiceActivity"),
                    Some(&t("settings:overlay.voiceActivityDescription")),
                    settings.voice_activity_toasts,
                    |checked, window, cx| {
                        update_overlay_settings(window, cx, |settings| {
                            settings.voice_activity_toasts = checked
                        });
                    },
                    cx,
                )
                .into_any_element(),
                settings_action_row(
                    "overlay-reset-positions",
                    &t("settings:overlay.positions"),
                    Some(&t("settings:overlay.positionsDescription")),
                    &t("settings:overlay.resetPositions"),
                    |window, cx| {
                        overlay::reset_positions(cx);
                        window.refresh();
                    },
                    cx,
                )
                .into_any_element(),
            ],
            cx,
        ))
        .child(settings_section(
            &t("settings:overlay.voiceWidget"),
            vec![
                overlay_choice_field(
                    "overlay-voice-members",
                    "settings:overlay.voiceMembers",
                    settings.voice_members,
                    |settings, choice| settings.voice_members = choice,
                    cx,
                ),
                overlay_choice_field(
                    "overlay-voice-names",
                    "settings:overlay.voiceNames",
                    settings.voice_names,
                    |settings, choice| settings.voice_names = choice,
                    cx,
                ),
                overlay_choice_field(
                    "overlay-voice-avatar-size",
                    "settings:overlay.voiceAvatarSize",
                    settings.voice_avatar_size,
                    |settings, choice| settings.voice_avatar_size = choice,
                    cx,
                ),
            ],
            cx,
        ))
        .into_any_element()
}
