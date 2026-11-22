use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, prelude::*};
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::{InputColor, InputColorProps};
use mutualzz_ui_core::profile_block_style::supports_profile_block_background_color;
use mutualzz_ui_core::{Size, SizeValue};

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

const DEFAULT_BACKGROUND_COLOR: &str = "#1a1a2e";

fn set_background_color(state: &Entity<ProfileEditorState>, color: Option<String>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| block.background_color = color);
    });
}

pub fn profile_block_background_color_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> Option<AnyElement> {
    if !supports_profile_block_background_color(block.content.type_name()) {
        return None;
    }
    let current = block
        .background_color
        .clone()
        .filter(|color| !color.is_empty());
    let reset_state = state.clone();
    let on_reset: Option<InspectorAction> = current.is_some().then(|| {
        Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
            set_background_color(&reset_state, None, cx)
        }) as InspectorAction
    });
    let change_state = state.clone();
    Some(profile_inspector_field(
        InspectorField::new(
            "inspector-background-color",
            t("settings:profile.inspector.backgroundColor"),
        )
        .hint(t(
            "settings:profile.inspector.blockBackgroundColorDescription",
        ))
        .on_reset(on_reset),
        Some(
            InputColor::new(
                "inspector-background-color-input",
                current.unwrap_or_else(|| DEFAULT_BACKGROUND_COLOR.to_owned()),
                InputColorProps {
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    ..InputColorProps::default()
                },
            )
            .on_change(move |color, _window, cx| {
                if color.is_empty() {
                    return;
                }
                set_background_color(&change_state, Some(color.to_string()), cx)
            })
            .into_any_element(),
        ),
        cx,
    ))
}
