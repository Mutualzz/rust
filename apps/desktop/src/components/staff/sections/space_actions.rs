use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Variant, theme_spacing};

use crate::components::modals::staff_space_action_confirm::StaffSpaceActionMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffSpaceModalRequest {
    Confirm(StaffSpaceActionMode),
    Vanity,
}

pub type StaffSpaceModalOpener = Rc<dyn Fn(StaffSpaceModalRequest, &mut Window, &mut App)>;

pub fn staff_space_actions_section(
    is_in_lockdown: bool,
    open_modal: StaffSpaceModalOpener,
) -> AnyElement {
    let button = |id: &'static str,
                  label_key: &str,
                  color: Option<Color>,
                  request: StaffSpaceModalRequest| {
        let open_modal = open_modal.clone();
        let default_props = crate::components::button::default_props();
        Button::new(
            id,
            t(label_key),
            ButtonProps {
                color: color.map_or(default_props.color, Into::into),
                variant: Variant::Soft,
                ..default_props
            },
        )
        .on_click(move |_event, window, cx| open_modal(request, window, cx))
    };
    let lockdown = if is_in_lockdown {
        button(
            "staff-space-lift",
            StaffSpaceActionMode::Lift.title_key(),
            Some(Color::Success),
            StaffSpaceModalRequest::Confirm(StaffSpaceActionMode::Lift),
        )
    } else {
        button(
            "staff-space-lockdown",
            StaffSpaceActionMode::Lockdown.title_key(),
            Some(Color::Warning),
            StaffSpaceModalRequest::Confirm(StaffSpaceActionMode::Lockdown),
        )
    };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(1.0))
        .child(lockdown)
        .child(button(
            "staff-space-vanity",
            "staff:space.actions.changeVanity",
            None,
            StaffSpaceModalRequest::Vanity,
        ))
        .child(button(
            "staff-space-delete",
            StaffSpaceActionMode::Delete.title_key(),
            Some(Color::Danger),
            StaffSpaceModalRequest::Confirm(StaffSpaceActionMode::Delete),
        ))
        .into_any_element()
}
