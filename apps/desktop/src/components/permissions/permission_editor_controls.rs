use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, KeyDownEvent, Pixels, ScrollHandle, Task, Window,
    div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::permission_groups::PermissionGroup;
use mutualzz_i18n::t;
use mutualzz_ui::{
    Input, InputProps, InputState, PaperProps, PaperVariant, Select, SelectOption, SelectProps,
    Surface,
};
use mutualzz_ui_core::{Size, SizeValue, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::smooth_scroll::smooth_scroll_into_view;

const CONTROLS_GAP: f32 = 10.0;
const BAR_RADIUS: f32 = 12.0;
const JUMP_OFFSET: f32 = 80.0;

pub type GroupBounds = Rc<RefCell<Vec<Bounds<Pixels>>>>;

pub fn permission_bar(cx: &App) -> Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: paper::embossed(5, 3),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_center()
    .justify_between()
    .gap(theme_spacing(3.0))
    .rounded(px(BAR_RADIUS))
    .py(theme_spacing(2.0))
    .px(theme_spacing(3.0))
}

pub fn permission_editor_controls(
    id: &'static str,
    search: &Entity<InputState>,
    groups: &[&'static PermissionGroup],
    on_jump: impl Fn(&'static str, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let options: Vec<SelectOption> = groups
        .iter()
        .map(|group| SelectOption {
            value: group.id.into(),
            label: group.title.into(),
            variant: None,
            content: None,
        })
        .collect();
    let group_ids: Vec<&'static str> = groups.iter().map(|group| group.id).collect();
    let escape_search = search.clone();
    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(CONTROLS_GAP))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        escape_search.update(cx, |input, cx| input.clear(window, cx));
                    }
                })
                .child(
                    Input::new(
                        id,
                        search,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                ),
        )
        .when(groups.len() > 1, |row| {
            row.child(
                Select::new(
                    gpui::SharedString::from(format!("{id}-jump")),
                    SelectProps {
                        size: SizeValue::Size(Size::Sm),
                        ..SelectProps::default()
                    },
                    options,
                    None,
                )
                .placeholder(t("space:roles.permissions.jumpToCategory"))
                .on_change(move |value, window, cx| {
                    if let Some(group_id) = group_ids.iter().find(|id| **id == value.as_ref()) {
                        on_jump(group_id, window, cx);
                    }
                }),
            )
        })
        .into_any_element()
}

pub fn jump_to_group<View: 'static>(
    scroll: ScrollHandle,
    bounds: GroupBounds,
    index: usize,
    cx: &mut Context<View>,
) -> Task<()> {
    smooth_scroll_into_view(
        scroll,
        move |_handle| {
            bounds.borrow().get(index).map(|group| Bounds {
                origin: point(group.origin.x, group.origin.y - px(JUMP_OFFSET)),
                size: group.size,
            })
        },
        cx,
    )
}
