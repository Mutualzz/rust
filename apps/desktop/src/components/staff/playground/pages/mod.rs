mod action_pages;
mod display_pages;
mod feedback_pages;
mod input_pages;
mod layout_pages;
mod overlay_pages;
mod selection_pages;

use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window};

use mutualzz_ui_core::{Color, Size, Variant};

use super::playground_docs::{
    PreviewThemeMode, StyleChange, StyleChangeHandler, StyleValues, docs_page,
};
use super::playground_registry::PlaygroundEntry;

pub(super) fn set_knobs<Knobs: 'static>(
    state: &Entity<Knobs>,
    cx: &mut App,
    change: impl FnOnce(&mut Knobs),
) {
    state.update(cx, |knobs, cx| {
        change(knobs);
        cx.notify();
    });
}

#[derive(Debug, Clone, Copy)]
pub(super) struct StyleState {
    pub variant: Variant,
    pub color: Color,
    pub size: Size,
}

impl StyleState {
    pub fn apply(&mut self, change: StyleChange) {
        match change {
            StyleChange::Variant(variant) => self.variant = variant,
            StyleChange::Color(color) => self.color = color,
            StyleChange::Size(size) => self.size = size,
        }
    }

    pub fn values(self) -> StyleValues {
        StyleValues {
            variant: Some(self.variant),
            color: Some(self.color),
            size: Some(self.size),
        }
    }
}

pub(super) trait StyledKnobs {
    fn apply_style(&mut self, change: StyleChange);
}

pub(super) fn style_handler<Knobs: StyledKnobs + 'static>(
    state: &Entity<Knobs>,
) -> StyleChangeHandler {
    let state = state.clone();
    Rc::new(move |change, _window, cx| set_knobs(&state, cx, |knobs| knobs.apply_style(change)))
}

pub(super) fn flag_handler<Knobs: 'static>(
    state: &Entity<Knobs>,
    field: fn(&mut Knobs) -> &mut bool,
) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |value, _window, cx| set_knobs(&state, cx, |knobs| *field(knobs) = value)
}

pub fn render_playground_page(
    entry: &'static PlaygroundEntry,
    preview: PreviewThemeMode,
    avatar_url: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match entry.id {
        "button" => action_pages::button_page(preview, window, cx),
        "icon-button" => action_pages::icon_button_page(preview, window, cx),
        "button-group" => action_pages::button_group_page(preview, window, cx),
        "input" => input_pages::input_page(preview, window, cx),
        "input-number" => input_pages::input_number_page(preview, window, cx),
        "input-password" => input_pages::input_password_page(preview, window, cx),
        "textarea" => input_pages::textarea_page(preview, window, cx),
        "select" => input_pages::select_page(preview, window, cx),
        "input-color" => input_pages::input_color_page(preview, window, cx),
        "checkbox" => selection_pages::checkbox_page(preview, window, cx),
        "radio" => selection_pages::radio_page(preview, window, cx),
        "switch" => selection_pages::switch_page(preview, window, cx),
        "slider" => selection_pages::slider_page(preview, window, cx),
        "stack" => layout_pages::stack_page(preview, window, cx),
        "circular-progress" => feedback_pages::circular_progress_page(preview, window, cx),
        "linear-progress" => feedback_pages::linear_progress_page(preview, window, cx),
        "skeleton" => feedback_pages::skeleton_page(preview, window, cx),
        "list" => layout_pages::list_page(preview, window, cx),
        "typography" => display_pages::typography_page(preview, window, cx),
        "avatar" => display_pages::avatar_page(preview, avatar_url, window, cx),
        "divider" => display_pages::divider_page(preview, window, cx),
        "link" => display_pages::link_page(preview, window, cx),
        "paper" => display_pages::paper_page(preview, window, cx),
        "tooltip" => overlay_pages::tooltip_page(preview, window, cx),
        "modal" => overlay_pages::modal_page(preview, window, cx),
        "popover" => overlay_pages::popover_page(preview, window, cx),
        "drawer" => overlay_pages::drawer_page(preview, window, cx),
        _ => docs_page(
            entry.name,
            "This page isn't ported to the Rust app yet.",
            Vec::new(),
            cx,
        ),
    }
}
