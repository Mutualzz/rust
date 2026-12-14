pub mod channel_thread_rows;
pub mod create_thread_modal;
pub mod thread_add_members_modal;
pub mod thread_chip;
pub mod thread_members_modal;
pub mod thread_settings_modal;

use gpui::{
    AnyElement, App, FocusHandle, FontWeight, Hsla, Pixels, SharedString, Window, div, prelude::*,
    px,
};
use mutualzz_client::threads::{THREAD_AUTO_ARCHIVE_MINUTES, auto_archive_label_key};
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui::{Select, SelectOption, SelectProps, StyledTypography, Switch, SwitchProps};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const FOCUS_RING_WIDTH: f32 = 2.0;
const FOCUS_RING_GAP: f32 = 2.0;

pub(crate) struct KeyboardFocus {
    pub handle: FocusHandle,
    pub ring_visible: bool,
}

pub(crate) fn keyboard_focus(id: &str, window: &mut Window, cx: &mut App) -> KeyboardFocus {
    let handle = window
        .use_keyed_state(
            SharedString::from(format!("{id}-focus")),
            cx,
            |_window, cx| cx.focus_handle().tab_stop(true),
        )
        .read(cx)
        .clone();
    let ring_visible = handle.is_focused(window) && window.last_input_was_keyboard();
    KeyboardFocus {
        handle,
        ring_visible,
    }
}

pub(crate) fn focus_ring(radius: Pixels, cx: &App) -> AnyElement {
    let reach = FOCUS_RING_GAP + FOCUS_RING_WIDTH;
    div()
        .absolute()
        .top(px(-reach))
        .left(px(-reach))
        .right(px(-reach))
        .bottom(px(-reach))
        .rounded(radius + px(reach))
        .border(px(FOCUS_RING_WIDTH))
        .border_color(cx.theme().colors.primary)
        .into_any_element()
}

pub fn thread_error_message(error: &anyhow::Error) -> String {
    let message = error.to_string();
    if message.trim().is_empty() {
        t("chat:threads.failed")
    } else {
        message
    }
}

pub(crate) fn labeled_column(label: String, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(control)
        .into_any_element()
}

pub(crate) fn auto_archive_select(
    id: &'static str,
    selected_minutes: u32,
    on_change: impl Fn(u32, &mut App) + 'static,
) -> AnyElement {
    let options = THREAD_AUTO_ARCHIVE_MINUTES
        .iter()
        .map(|minutes| SelectOption {
            value: minutes.to_string().into(),
            label: t(&auto_archive_label_key(*minutes)).into(),
            variant: None,
            content: None,
        })
        .collect();
    labeled_column(
        t("chat:threads.autoArchive"),
        Select::new(
            id,
            SelectProps::default(),
            options,
            Some(SharedString::from(selected_minutes.to_string())),
        )
        .on_change(move |value, _window, cx| {
            if let Ok(minutes) = value.parse::<u32>() {
                on_change(minutes, cx);
            }
        })
        .into_any_element(),
    )
}

pub(crate) fn switch_row(
    id: &'static str,
    label: String,
    hint: Option<String>,
    checked: bool,
    hint_color: Hsla,
    on_change: impl Fn(bool, &mut App) + 'static,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .children(hint.map(|hint| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(hint_color)
                        .child(hint)
                })),
        )
        .child(
            Switch::new(
                id,
                SwitchProps {
                    checked,
                    ..SwitchProps::default()
                },
            )
            .on_change(move |checked, _window, cx| on_change(checked, cx)),
        )
        .into_any_element()
}
