use gpui::{AnyElement, Div, ElementId, SharedString, Stateful, div, prelude::*};
use mutualzz_ui_core::theme_spacing;

const TEXT_WIDTHS: [f32; 8] = [0.72, 0.48, 0.86, 0.38, 0.64, 0.55, 0.92, 0.44];

const NAME_WIDTHS: [f32; 6] = [96.0, 128.0, 80.0, 112.0, 104.0, 72.0];

pub fn pick_name_width(index: usize, offset: usize) -> f32 {
    NAME_WIDTHS[(index + offset) % NAME_WIDTHS.len()]
}

pub fn pick_text_width(index: usize, offset: usize) -> f32 {
    TEXT_WIDTHS[(index + offset) % TEXT_WIDTHS.len()]
}

pub fn loading_status(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::accesskit::Role::Status)
        .aria_label(label.into())
}

pub fn skeleton_group(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: usize,
    spacing: f32,
    render: impl Fn(usize) -> AnyElement,
) -> Stateful<Div> {
    loading_status(id, label)
        .flex()
        .flex_col()
        .gap(theme_spacing(spacing))
        .w_full()
        .children((0..count).map(render))
}
