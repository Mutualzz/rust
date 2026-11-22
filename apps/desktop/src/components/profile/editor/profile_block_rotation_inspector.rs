use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, prelude::*};
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::{Slider, SliderProps, SliderValueLabelDisplay};
use mutualzz_ui_core::profile_canvas::{
    PROFILE_BLOCK_ROTATION_MAX, ProfileBlockKind, supports_profile_block_rotation,
};

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

fn set_rotation(state: &Entity<ProfileEditorState>, rotation: Option<f64>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| block.rotation = rotation);
    });
}

pub fn profile_block_rotation_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> Option<AnyElement> {
    let kind = ProfileBlockKind::from_type_name(block.content.type_name())?;
    if !supports_profile_block_rotation(kind) {
        return None;
    }
    let rotation = block.rotation.unwrap_or(0.0);
    let reset_state = state.clone();
    let on_reset: Option<InspectorAction> = (rotation != 0.0).then(|| {
        Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
            set_rotation(&reset_state, None, cx)
        }) as InspectorAction
    });
    let change_state = state.clone();
    Some(profile_inspector_field(
        InspectorField::new(
            "inspector-rotation",
            t("settings:profile.inspector.fields.rotation"),
        )
        .value(format!("{rotation}°"))
        .on_reset(on_reset),
        Some(
            Slider::new(
                "inspector-rotation-slider",
                SliderProps {
                    min: -PROFILE_BLOCK_ROTATION_MAX as f32,
                    max: PROFILE_BLOCK_ROTATION_MAX as f32,
                    step: 1.0,
                    value_label_display: SliderValueLabelDisplay::Auto,
                    ..SliderProps::default()
                },
                rotation as f32,
            )
            .value_label_format(|value| format!("{value}°").into())
            .on_change(move |value, _window, cx| {
                let value = f64::from(value);
                set_rotation(&change_state, (value != 0.0).then_some(value), cx)
            })
            .into_any_element(),
        ),
        cx,
    ))
}
