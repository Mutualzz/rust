use gpui::{AnyElement, App, Entity, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, InputColor, InputColorProps, InputNumber, InputNumberProps,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::avatar::use_avatar_draw::{AvatarDrawState, size_text};

fn labelled(label: String, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(div().typography(TypographyLevel::BodyXs).child(label))
        .child(control)
        .into_any_element()
}

pub fn avatar_draw_controls(
    state: &Entity<AvatarDrawState>,
    compact: bool,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let eraser_mode = snapshot.eraser_mode;
    let saving = snapshot.saving;
    let size = SizeValue::Size(if compact { Size::Sm } else { Size::Md });
    let eraser_state = state.clone();
    let size_state = state.clone();
    let brush_state = state.clone();
    let background_state = state.clone();
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(theme_spacing(1.25))
        .child(
            Button::new(
                "avatar-draw-tool",
                if eraser_mode {
                    t("settings:profile.avatar.draw.eraser")
                } else {
                    t("settings:profile.avatar.draw.brush")
                },
                ButtonProps {
                    color: Color::Neutral.into(),
                    full_width: true,
                    disabled: saving,
                    size,
                    ..ButtonProps::default()
                },
            )
            .start_decorator(
                Icon::new(if eraser_mode {
                    IconName::Eraser
                } else {
                    IconName::PaintBrush
                })
                .weight(Weight::Fill),
            )
            .on_click(move |_event, _window, cx| {
                eraser_state.update(cx, |state, cx| {
                    state.toggle_eraser();
                    cx.notify();
                });
            }),
        )
        .child(labelled(
            if eraser_mode {
                t("settings:profile.avatar.draw.eraserSize")
            } else {
                t("settings:profile.avatar.draw.brushSize")
            },
            InputNumber::new(
                "avatar-draw-size",
                size_text(snapshot.size),
                InputNumberProps {
                    disabled: saving,
                    full_width: true,
                    size,
                    ..InputNumberProps::default()
                },
            )
            .on_change(move |value, _window, cx| {
                let parsed = value.trim().parse::<f64>().unwrap_or(f64::NAN);
                size_state.update(cx, |state, cx| {
                    state.size = parsed;
                    cx.notify();
                });
            })
            .into_any_element(),
        ))
        .when(!eraser_mode, |column| {
            column.child(labelled(
                t("settings:profile.avatar.draw.brushColor"),
                InputColor::new(
                    "avatar-draw-brush-color",
                    snapshot.brush_color.clone(),
                    InputColorProps {
                        disabled: saving,
                        size,
                        full_width: true,
                        show_random: true,
                        ..InputColorProps::default()
                    },
                )
                .on_change(move |color, _window, cx| {
                    brush_state.update(cx, |state, cx| {
                        state.brush_color = color;
                        cx.notify();
                    });
                })
                .into_any_element(),
            ))
        })
        .child(labelled(
            t("settings:profile.avatar.draw.backgroundColor"),
            InputColor::new(
                "avatar-draw-background-color",
                snapshot.background_color.clone(),
                InputColorProps {
                    disabled: saving,
                    size,
                    full_width: true,
                    show_random: true,
                    ..InputColorProps::default()
                },
            )
            .on_change(move |color, _window, cx| {
                background_state.update(cx, |state, cx| {
                    state.background_color = color;
                    cx.notify();
                });
            })
            .into_any_element(),
        ))
        .into_any_element()
}
