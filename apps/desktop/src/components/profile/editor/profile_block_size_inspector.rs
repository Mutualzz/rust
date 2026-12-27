use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*};
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::{Slider, SliderProps, SliderValueLabelDisplay};
use mutualzz_ui_core::profile_canvas::{
    BlockRect, ProfileBlockKind, clamp_block, profile_block_size_limits,
};
use mutualzz_ui_core::theme_spacing;

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

#[derive(Clone, Copy)]
enum SizeAxis {
    Width,
    Height,
}

fn set_size(state: &Entity<ProfileEditorState>, axis: SizeAxis, value: f64, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| {
            let Some(kind) = ProfileBlockKind::from_type_name(block.content.type_name()) else {
                return;
            };
            let mut rect = BlockRect {
                x: block.x,
                y: block.y,
                width: block.width,
                height: block.height,
            };
            match axis {
                SizeAxis::Width => rect.width = value,
                SizeAxis::Height => rect.height = value,
            }
            let clamped = clamp_block(kind, rect);
            block.x = clamped.x;
            block.y = clamped.y;
            block.width = clamped.width;
            block.height = clamped.height;
        });
    });
}

fn size_field(
    state: &Entity<ProfileEditorState>,
    axis: SizeAxis,
    current: f64,
    limits: (f64, f64, f64),
    cx: &App,
) -> AnyElement {
    let (min, max, recommended) = limits;
    let (id, label, hint_key) = match axis {
        SizeAxis::Width => (
            "inspector-width",
            t("settings:profile.inspector.fields.width"),
            "settings:profile.inspector.fields.widthHint",
        ),
        SizeAxis::Height => (
            "inspector-height",
            t("settings:profile.inspector.fields.height"),
            "settings:profile.inspector.fields.heightHint",
        ),
    };
    let reset_state = state.clone();
    let on_reset: Option<InspectorAction> = (current != recommended).then(|| {
        Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
            set_size(&reset_state, axis, recommended, cx)
        }) as InspectorAction
    });
    let change_state = state.clone();
    profile_inspector_field(
        InspectorField::new(id, label)
            .value(format!("{}%", current.round()))
            .hint(t_args(
                hint_key,
                &[("recommended", &recommended), ("min", &min), ("max", &max)],
            ))
            .on_reset(on_reset)
            .reset_label(t("settings:profile.inspector.fields.useRecommended")),
        Some(
            Slider::new(
                SharedString::from(format!("{id}-slider")),
                SliderProps {
                    min: min as f32,
                    max: max as f32,
                    step: 1.0,
                    value_label_display: SliderValueLabelDisplay::Auto,
                    ..SliderProps::default()
                },
                current as f32,
            )
            .value_label_format(|value| format!("{value}%").into())
            .on_change(move |value, _window, cx| {
                set_size(&change_state, axis, f64::from(value), cx)
            })
            .into_any_element(),
        ),
        cx,
    )
}

pub fn profile_block_size_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> Option<AnyElement> {
    let kind = ProfileBlockKind::from_type_name(block.content.type_name())?;
    let limits = profile_block_size_limits(kind);
    Some(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(size_field(
                state,
                SizeAxis::Width,
                block.width,
                (limits.min_width, limits.max_width, limits.recommended_width),
                cx,
            ))
            .child(size_field(
                state,
                SizeAxis::Height,
                block.height,
                (
                    limits.min_height,
                    limits.max_height,
                    limits.recommended_height,
                ),
                cx,
            ))
            .into_any_element(),
    )
}
