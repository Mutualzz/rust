use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::{DEFAULT_IDLE_THRESHOLD_MINUTES, IDLE_THRESHOLD_MINUTES};
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing, with_alpha};

use crate::components::modals::switch_runtime_confirm::{
    SwitchRuntimeConfirmProps, switch_runtime_confirm,
};
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsAction, NotificationsHandler,
};
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field_owned, settings_toggle_row,
};
use crate::main_process::{autostart, runtime};
use crate::stores::app_store::{AppStore, BADGE_COLOR_PRESETS};

const MINUTE_MS: u64 = 60_000;
const SECTION_SPACING: f32 = 7.5;
const SWATCH_SIZE: f32 = 32.0;
const SELECTED_BORDER: f32 = 3.0;
const UNSELECTED_BORDER: f32 = 2.0;
const SELECTED_RING: f32 = 2.0;
const SELECTED_BORDER_ALPHA: u8 = 30;

pub fn update_store(window: &mut Window, cx: &mut App, change: impl FnOnce(&mut AppStore)) {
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

fn idle_select(current: u64, on_action: NotificationsHandler, cx: &App) -> AnyElement {
    let current = IDLE_THRESHOLD_MINUTES
        .into_iter()
        .find(|minutes| minutes * MINUTE_MS == current)
        .unwrap_or(DEFAULT_IDLE_THRESHOLD_MINUTES)
        * MINUTE_MS;
    settings_select_field_owned(
        "idle-threshold",
        &t("settings:notifications.idleTimeout"),
        Some(&t("settings:notifications.idleTimeoutDescription")),
        current.to_string(),
        IDLE_THRESHOLD_MINUTES
            .into_iter()
            .map(|minutes| {
                (
                    (minutes * MINUTE_MS).to_string(),
                    t_count("common:duration.minutes", minutes as i64, &[]).into(),
                )
            })
            .collect(),
        move |value, _window, cx| {
            if let Ok(milliseconds) = value.parse::<u64>() {
                on_action(NotificationsAction::SetIdleThreshold(milliseconds), cx);
            }
        },
        cx,
    )
    .into_any_element()
}
pub fn app_desktop_settings(
    idle_threshold_ms: u64,
    on_notifications_action: NotificationsHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let launch_at_login = window.use_keyed_state("desktop-launch-at-login", cx, |_window, _cx| {
        autostart::get_autostart()
    });
    let store = cx.global::<AppStore>().clone();

    let launch_state = launch_at_login.clone();
    let rows = vec![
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
        idle_select(idle_threshold_ms, on_notifications_action, cx),
        badge_color_picker(&store.badge_color, cx),
    ];
    let runtime = runtime::can_switch_to_classic().then(|| runtime_section(window, cx));
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(SECTION_SPACING))
        .children(runtime)
        .child(settings_section("", rows, cx))
        .into_any_element()
}

fn runtime_section(window: &mut Window, cx: &mut App) -> AnyElement {
    let confirm_open =
        window.use_keyed_state("desktop-switch-runtime-confirm", cx, |_window, _cx| false);
    let open_state = confirm_open.clone();
    let toggle = settings_toggle_row(
        "desktop-new-runtime",
        &t("settings:desktop.newRuntime"),
        Some(&t("settings:desktop.newRuntimeDescription")),
        true,
        move |checked, _window, cx| {
            if !checked {
                open_state.update(cx, |open, cx| {
                    *open = true;
                    cx.notify();
                });
            }
        },
        cx,
    )
    .into_any_element();
    let confirm = confirm_open.read(cx).then(|| {
        let close_state = confirm_open.clone();
        let confirm_state = confirm_open.clone();
        switch_runtime_confirm(
            SwitchRuntimeConfirmProps {
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |open, cx| {
                        *open = false;
                        cx.notify();
                    });
                }),
                on_confirm: Rc::new(move |_window, cx| {
                    confirm_state.update(cx, |open, cx| {
                        *open = false;
                        cx.notify();
                    });
                    runtime::switch_to_classic(cx);
                }),
            },
            window,
            cx,
        )
    });
    settings_section("", vec![toggle], cx)
        .children(confirm)
        .into_any_element()
}
