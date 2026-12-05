use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Pixels, SharedString, Window, anchored, deferred, div, point,
    prelude::*, px,
};
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{SurfaceRole, WallpaperSurfaceRole, theme_spacing};

use crate::components::paper::{self, paper};

const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_ELEVATION: i8 = 8;
const POPOVER_PRIORITY: usize = 3;

pub type TriggerBounds = Rc<Cell<Option<Bounds<Pixels>>>>;
pub type PopoverClose = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct EditorPopover {
    pub id: SharedString,
    pub trigger_bounds: TriggerBounds,
    pub width: f32,
    pub max_height: f32,
    pub padding: f32,
    pub on_close: PopoverClose,
}

pub fn popover_trigger(trigger_bounds: &TriggerBounds, trigger: impl IntoElement) -> AnyElement {
    let bounds_cell = trigger_bounds.clone();
    div()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            bounds_cell.set(children_bounds.first().copied());
        })
        .child(trigger)
        .into_any_element()
}

pub fn editor_popover(popover: EditorPopover, content: AnyElement, cx: &App) -> Option<AnyElement> {
    let EditorPopover {
        id,
        trigger_bounds,
        width,
        max_height,
        padding,
        on_close,
    } = popover;
    let bounds = trigger_bounds.get()?;
    Some(
        deferred(
            anchored()
                .position(point(bounds.right() + px(POPOVER_OFFSET), bounds.top()))
                .snap_to_window()
                .child(
                    paper(
                        PaperProps {
                            elevation: POPOVER_ELEVATION,
                            surface_role: Some(SurfaceRole::Wallpaper(
                                WallpaperSurfaceRole::Popout,
                            )),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .id(id)
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        mutualzz_ui::QUICK_TRANSITION,
                        gpui::css_ease,
                    )
                    .occlude()
                    .flex_col()
                    .w(px(width))
                    .max_h(px(max_height))
                    .overflow_y_scroll()
                    .p(theme_spacing(padding))
                    .on_mouse_down_out(move |_event, window, cx| on_close(window, cx))
                    .child(mutualzz_ui::occluder())
                    .child(content),
                ),
        )
        .with_priority(POPOVER_PRIORITY)
        .into_any_element(),
    )
}
