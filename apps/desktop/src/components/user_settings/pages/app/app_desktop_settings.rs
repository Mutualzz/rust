use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, StyledTypography};
use mutualzz_ui_core::{
    Size, SizeValue, TypographyLevel, Variant, parse_color, theme_spacing, with_alpha,
};

use crate::components::button;
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field_owned, settings_toggle_row,
};
use crate::main_process::autostart;
use crate::stores::app_store::{
    AppStore, BADGE_COLOR_PRESETS, MEDIA_APPS, SCREEN_SHARE_QUALITY_OPTIONS,
};

const SWATCH_SIZE: f32 = 32.0;
const SELECTED_BORDER: f32 = 3.0;
const UNSELECTED_BORDER: f32 = 2.0;
const SELECTED_RING: f32 = 2.0;
const SELECTED_BORDER_ALPHA: u8 = 30;
const MUSIC_APP_MIN_WIDTH: f32 = 160.0;
const MUSIC_APP_GAP: f32 = 8.0;

fn update_store(window: &mut Window, cx: &mut App, change: impl FnOnce(&mut AppStore)) {
    cx.update_global::<AppStore, _>(|store, _cx| change(store));
    crate::stores::presence_refresh::request(cx);
    window.refresh();
}

fn badge_color_picker(selected: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.typography.colors.muted;
    let neutral = theme.colors.neutral;
    let primary = theme.colors.primary;
    let swatches = BADGE_COLOR_PRESETS.iter().map(|color| {
        let color = *color;
        let is_selected = selected == color;
        let fill = parse_color(color).unwrap_or_default();
        div()
            .id(SharedString::from(format!("badge-color-{color}")))
            .flex_none()
            .size(px(SWATCH_SIZE))
            .rounded_full()
            .bg(fill)
            .cursor_pointer()
            .when(is_selected, |swatch| {
                swatch
                    .border(px(SELECTED_BORDER))
                    .border_color(with_alpha(neutral, SELECTED_BORDER_ALPHA))
                    .shadow(vec![gpui::BoxShadow {
                        color: primary,
                        offset: gpui::point(px(0.0), px(0.0)),
                        blur_radius: px(0.0),
                        spread_radius: px(SELECTED_RING),
                        inset: false,
                    }])
            })
            .when(!is_selected, |swatch| {
                swatch
                    .border(px(UNSELECTED_BORDER))
                    .border_color(gpui::transparent_black())
            })
            .on_click(move |_event, window, cx| {
                update_store(window, cx, |store| store.set_badge_color(color));
            })
    });
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(t("settings:desktop.badgeColor")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:desktop.badgeColorDescription")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.0))
                .children(swatches),
        )
        .into_any_element()
}

fn music_apps(disabled: &[String], cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let enabled_count = MEDIA_APPS
        .iter()
        .filter(|(_name, application_id)| !disabled.iter().any(|id| id == application_id))
        .count();
    let all_enabled = enabled_count == MEDIA_APPS.len();
    let defaults = button::default_props();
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
                            ..defaults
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

pub fn app_desktop_settings(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let launch_at_login = window.use_keyed_state("desktop-launch-at-login", cx, |_window, _cx| {
        autostart::get_autostart()
    });
    let store = cx.global::<AppStore>().clone();

    let launch_state = launch_at_login.clone();
    let mut rows = vec![
        settings_toggle_row(
            "desktop-launch-at-login",
            &t("settings:desktop.launchAtLogin"),
            Some(&t("settings:desktop.launchAtLoginDescription")),
            *launch_at_login.read(cx),
            move |checked, _window, cx| {
                let applied = autostart::set_autostart(checked);
                launch_state.update(cx, |value, cx| {
                    *value = if applied { checked } else { !checked };
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element(),
        badge_color_picker(&store.badge_color, cx),
        settings_toggle_row(
            "desktop-screen-share-audio",
            &t("settings:desktop.screenShareIncludeAudio"),
            Some(&t("settings:desktop.screenShareIncludeAudioDescription")),
            store.screen_share_include_audio,
            |checked, window, cx| {
                update_store(window, cx, |store| {
                    store.screen_share_include_audio = checked;
                    store.save();
                });
            },
            cx,
        )
        .into_any_element(),
        settings_select_field_owned(
            "desktop-screen-share-quality",
            &t("settings:desktop.screenShareQuality"),
            Some(&t("settings:desktop.screenShareQualityDescription")),
            store.screen_share_quality.clone(),
            SCREEN_SHARE_QUALITY_OPTIONS
                .iter()
                .map(|(value, label)| ((*value).to_owned(), t(label).into()))
                .collect(),
            |value, window, cx| {
                update_store(window, cx, |store| {
                    store.screen_share_quality = value.to_string();
                    store.save();
                });
            },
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
    ];

    let mut music = vec![
        settings_toggle_row(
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
        )
        .into_any_element(),
    ];
    if store.share_music_activity {
        music.push(music_apps(&store.disabled_music_apps, cx));
    }
    rows.push(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .children(music)
            .into_any_element(),
    );

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .child(settings_section(&t("settings:desktop.title"), rows, cx))
}
