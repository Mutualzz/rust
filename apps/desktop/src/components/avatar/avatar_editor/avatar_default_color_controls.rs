use gpui::{AnyElement, App, Entity, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui::{Checkbox, CheckboxProps, InputColor, InputColorProps};
use mutualzz_ui_core::theme_spacing;

use crate::components::avatar::use_default_avatar::DefaultAvatarState;

pub fn avatar_default_color_controls(
    state: &Entity<DefaultAvatarState>,
    row: bool,
    cx: &App,
) -> AnyElement {
    let custom_color = state.read(cx).custom_color.clone();
    let toggle_state = state.clone();
    let color_state = state.clone();
    div()
        .flex()
        .map(|stack| {
            if row {
                stack.flex_row()
            } else {
                stack.flex_col()
            }
        })
        .items_center()
        .gap(theme_spacing(1.25))
        .child(
            Checkbox::new(
                "avatars-custom-color",
                CheckboxProps {
                    checked: custom_color.is_some(),
                    ..CheckboxProps::default()
                },
            )
            .label(t("settings:profile.avatar.presets.customColor"))
            .on_change(move |_checked, _window, cx| {
                toggle_state.update(cx, |state, cx| state.toggle_custom_color(cx));
            }),
        )
        .children(custom_color.map(|color| {
            InputColor::new(
                "avatars-color",
                color,
                InputColorProps {
                    show_random: true,
                    ..InputColorProps::default()
                },
            )
            .on_change(move |value, _window, cx| {
                color_state.update(cx, |state, cx| {
                    state.set_custom_color(value.to_string(), cx)
                });
            })
        }))
        .into_any_element()
}
