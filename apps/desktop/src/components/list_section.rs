use gpui::{App, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{StyledTypography, icon_slot};
use mutualzz_ui_core::TypographyLevel;

const CARET_SIZE: f32 = 12.0;

pub fn list_section_header(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    open: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .user_select_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .child(
            div()
                .typography(TypographyLevel::LabelXs)
                .child(name.into()),
        )
        .child(icon_slot(
            CARET_SIZE,
            Icon::new(if open {
                IconName::CaretDown
            } else {
                IconName::CaretRight
            })
            .weight(Weight::Bold),
        ))
        .on_click(move |_event, window, cx| on_toggle(window, cx))
}
