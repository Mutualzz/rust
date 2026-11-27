use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_client::keyboard_shortcuts::{
    ShortcutId, current_platform, format_for_display, is_keyboard_shortcut_customized,
    shortcut_for, system_shortcut_warning,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::global_keyboard_shortcuts::{
    KeybindRecorder, cancel_recording, start_recording,
};
use crate::components::user_settings::settings_field::{
    settings_section_described, settings_toggle_row,
};
use crate::main_process::global_shortcuts;
use crate::stores::app_store::AppStore;
use mutualzz_ui::StyledNumerals;

const VALUE_MIN_WIDTH: f32 = 96.0;

fn shortcut_row(id: ShortcutId, cx: &App) -> AnyElement {
    let theme = cx.theme().clone();
    let platform = current_platform();
    let overrides = &cx.global::<AppStore>().keyboard_shortcuts;
    let hotkey = shortcut_for(overrides, id);
    let recorder = cx.try_global::<KeybindRecorder>();
    let is_recording = recorder.is_some_and(|recorder| recorder.recording == Some(id));
    let conflict = recorder
        .and_then(|recorder| recorder.conflict)
        .filter(|(source, _other)| *source == id)
        .map(|(_source, other)| other);
    let is_customized = is_keyboard_shortcut_customized(id, overrides);
    let warning = system_shortcut_warning(&hotkey, platform).filter(|_| !is_recording);
    let is_taken_globally = cx.global::<AppStore>().voice_shortcuts_work_everywhere
        && global_shortcuts::failures(cx).contains(&id);
    let value = if is_recording {
        t("settings:keybinds.pressKey").to_owned()
    } else if hotkey.trim().is_empty() {
        t("settings:keybinds.disabled").to_owned()
    } else {
        format_for_display(&hotkey, platform)
    };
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
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(t(id.label_key())),
                )
                .children(conflict.map(|other| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.colors.danger)
                        .child(t_args(
                            "settings:keybinds.conflict",
                            &[("action", &t(other.label_key()))],
                        ))
                }))
                .children(warning.map(|warning| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.colors.warning)
                        .child(warning.message())
                }))
                .when(is_taken_globally && !is_recording, |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(theme.colors.danger)
                            .child(t("settings:keybinds.globalTaken")),
                    )
                }),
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
                        SharedString::from(format!("keybind-edit-{}", id.storage_key())),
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
                            start_recording(id, cx);
                        }
                    }),
                )
                .when(is_customized && !is_recording, |row| {
                    row.child(
                        Button::new(
                            SharedString::from(format!("keybind-reset-{}", id.storage_key())),
                            t("settings:keybinds.reset"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Plain,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            cx.update_global::<AppStore, _>(|store, _cx| {
                                store.reset_keyboard_shortcut(id)
                            });
                            window.refresh();
                        }),
                    )
                }),
        )
        .into_any_element()
}

pub fn app_keybinds_settings(_window: &mut Window, cx: &mut App) -> impl IntoElement {
    let muted = cx.theme().typography.colors.muted;
    let mut rows: Vec<AnyElement> = ShortcutId::ALL
        .iter()
        .map(|id| shortcut_row(*id, cx))
        .collect();
    rows.push(
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(t("settings:keybinds.clearHint"))
            .into_any_element(),
    );
    rows.push(
        div()
            .flex()
            .child(
                Button::new(
                    "keybind-reset-all",
                    t("settings:keybinds.resetAll"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Outlined,
                        ..ButtonProps::default()
                    },
                )
                .on_click(|_event, window, cx| {
                    cx.update_global::<AppStore, _>(|store, _cx| store.reset_keyboard_shortcuts());
                    window.refresh();
                }),
            )
            .into_any_element(),
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .child(settings_section_described(
            &t("settings:keybinds.title"),
            Some(&t("settings:keybinds.description")),
            vec![
                settings_toggle_row(
                    "keybinds-voice-everywhere",
                    &t("settings:keybinds.voiceEverywhere.title"),
                    Some(&t("settings:keybinds.voiceEverywhere.description")),
                    cx.global::<AppStore>().voice_shortcuts_work_everywhere,
                    |checked, window, cx| {
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.set_voice_shortcuts_work_everywhere(checked)
                        });
                        window.refresh();
                    },
                    cx,
                )
                .into_any_element(),
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .children(rows)
                    .into_any_element(),
            ],
            cx,
        ))
}
