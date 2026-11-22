use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, prelude::*};
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::{Slider, SliderProps, SliderValueLabelDisplay};
use mutualzz_ui_core::profile_block_style::{
    PROFILE_BLOCK_CORNER_RADIUS_MAX, PROFILE_BLOCK_CORNER_RADIUS_MIN,
    clamp_profile_block_corner_radius, resolve_profile_block_corner_radius,
};

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

fn set_corner_radius(state: &Entity<ProfileEditorState>, radius: Option<f64>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| block.corner_radius = radius);
    });
}

pub fn profile_block_corner_radius_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> AnyElement {
    let radius =
        resolve_profile_block_corner_radius(block.content.type_name(), block.corner_radius);
    let reset_state = state.clone();
    let on_reset: Option<InspectorAction> = block.corner_radius.is_some().then(|| {
        Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
            set_corner_radius(&reset_state, None, cx)
        }) as InspectorAction
    });
    let change_state = state.clone();
    profile_inspector_field(
        InspectorField::new(
            "inspector-corner-radius",
            t("settings:profile.inspector.fields.cornerRadius"),
        )
        .value(format!("{radius}px"))
        .on_reset(on_reset),
        Some(
            Slider::new(
                "inspector-corner-radius-slider",
                SliderProps {
                    min: PROFILE_BLOCK_CORNER_RADIUS_MIN as f32,
                    max: PROFILE_BLOCK_CORNER_RADIUS_MAX as f32,
                    step: 1.0,
                    value_label_display: SliderValueLabelDisplay::Auto,
                    ..SliderProps::default()
                },
                radius as f32,
            )
            .value_label_format(|value| format!("{value}px").into())
            .on_change(move |value, _window, cx| {
                set_corner_radius(
                    &change_state,
                    Some(clamp_profile_block_corner_radius(f64::from(value))),
                    cx,
                )
            })
            .into_any_element(),
        ),
        cx,
    )
}
