use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, KeyDownEvent, Task, TransitionProperty, Window,
    anchored, cubic_bezier, deferred, div, hsla, point, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, PaperVariant, Size, SizeValue, SurfaceRole,
    TypographyColor, TypographyColorValue, resolve_size,
};

use crate::paper::{PaperProps, paper};

const SMALL_EXTENT: f32 = 240.0;
const MEDIUM_EXTENT: f32 = 320.0;
const LARGE_EXTENT: f32 = 360.0;
const SLIDE_DURATION: Duration = Duration::from_millis(300);
const SLIDE_EASING: (f32, f32, f32, f32) = (0.4, 0.0, 0.2, 1.0);
const BACKDROP_ALPHA: f32 = 0.4;
const BACKDROP_BLUR: f32 = 4.0;
const DRAWER_PRIORITY: usize = 1;

pub type DrawerCloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawerAnchor {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawerProps {
    pub color: ColorValue,
    pub variant: PaperVariant,
    pub size: SizeValue,
    pub elevation: u8,
    pub anchor: DrawerAnchor,
    pub hide_backdrop: bool,
}

impl Default for DrawerProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            variant: PaperVariant::Elevation,
            size: SizeValue::Size(Size::Md),
            elevation: 0,
            anchor: DrawerAnchor::Left,
            hide_backdrop: false,
        }
    }
}

pub fn drawer_extent(size: SizeValue) -> f32 {
    resolve_size(size, SMALL_EXTENT, MEDIUM_EXTENT, LARGE_EXTENT)
}

pub fn hidden_drawer_offset(anchor: DrawerAnchor, extent: f32) -> (f32, f32) {
    match anchor {
        DrawerAnchor::Left => (-extent, 0.0),
        DrawerAnchor::Right => (extent, 0.0),
        DrawerAnchor::Top => (0.0, -extent),
        DrawerAnchor::Bottom => (0.0, extent),
    }
}

struct DrawerState {
    mounted: bool,
    shown: bool,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    unmount: Option<Task<()>>,
}

#[derive(IntoElement)]
pub struct Drawer {
    id: ElementId,
    open: bool,
    props: DrawerProps,
    on_close: DrawerCloseHandler,
    content: Vec<AnyElement>,
}

impl Drawer {
    pub fn new(
        id: impl Into<ElementId>,
        open: bool,
        props: DrawerProps,
        on_close: DrawerCloseHandler,
    ) -> Self {
        Self {
            id: id.into(),
            open,
            props,
            on_close,
            content: Vec::new(),
        }
    }
}

impl ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| DrawerState {
            mounted: false,
            shown: false,
            focus: cx.focus_handle(),
            return_focus: None,
            unmount: None,
        });
        let focus_handle = state.read(cx).focus.clone();
        let mounted = state.read(cx).mounted;
        let shown = state.read(cx).shown;
        if self.open {
            if !mounted {
                state.update(cx, |state, _cx| {
                    state.mounted = true;
                    state.shown = false;
                    state.unmount = None;
                });
                window.request_animation_frame();
            } else if !shown {
                let previous = window.focused(cx);
                window.focus(&focus_handle, cx);
                state.update(cx, |state, _cx| {
                    state.shown = true;
                    state.unmount = None;
                    state.return_focus = previous;
                });
            }
        } else if mounted && state.read(cx).unmount.is_none() {
            let previous = state.update(cx, |state, _cx| state.return_focus.take());
            if shown && let Some(previous) = previous {
                window.focus(&previous, cx);
            }
            state.update(cx, |state, cx| {
                state.shown = false;
                state.unmount = Some(cx.spawn(async move |state, cx| {
                    cx.background_executor().timer(SLIDE_DURATION).await;
                    let _ = state.update(cx, |state, cx| {
                        state.mounted = false;
                        state.unmount = None;
                        cx.notify();
                    });
                }));
            });
        }

        let mounted = state.read(cx).mounted;
        let shown = state.read(cx).shown;
        if !mounted {
            return div().into_any_element();
        }

        let viewport = window.viewport_size();
        let anchor = props.anchor;
        let extent = drawer_extent(props.size);
        let (offset_x, offset_y) = if shown {
            (0.0, 0.0)
        } else {
            hidden_drawer_offset(anchor, extent)
        };
        let vertical_edge = matches!(anchor, DrawerAnchor::Left | DrawerAnchor::Right);
        let show_backdrop = self.open && !props.hide_backdrop;
        let escape_close = self.on_close.clone();
        let backdrop_close = self.on_close;
        let (x1, y1, x2, y2) = SLIDE_EASING;

        let panel = div()
            .id(self.id)
            .absolute()
            .map(|panel| match anchor {
                DrawerAnchor::Left => panel.top_0().left_0().h_full().w(px(extent)),
                DrawerAnchor::Right => panel.top_0().right_0().h_full().w(px(extent)),
                DrawerAnchor::Top => panel.top_0().left_0().w_full().h(px(extent)),
                DrawerAnchor::Bottom => panel.bottom_0().left_0().w_full().h(px(extent)),
            })
            .flex()
            .translate(px(offset_x), px(offset_y))
            .transition_properties(
                &[TransitionProperty::Transform],
                SLIDE_DURATION,
                cubic_bezier(x1, y1, x2, y2),
            )
            .occlude()
            .track_focus(&focus_handle)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    escape_close(window, cx);
                }
            })
            .child(
                paper(
                    PaperProps {
                        color: props.color,
                        text_color: TypographyColorValue::Theme(TypographyColor::Primary),
                        variant: props.variant,
                        elevation: props.elevation,
                        surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                    },
                    cx,
                )
                .id("drawer-surface")
                .relative()
                .size_full()
                .overflow_y_scroll()
                .map(|surface| {
                    if vertical_edge {
                        surface.flex_col()
                    } else {
                        surface.flex_row()
                    }
                })
                .child(crate::occluder::occluder())
                .children(self.content),
            );

        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                div()
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .when(show_backdrop, |root| {
                        root.child(crate::occluder::occluder()).child(
                            div()
                                .id("drawer-backdrop")
                                .absolute()
                                .inset_0()
                                .bg(hsla(0.0, 0.0, 0.0, BACKDROP_ALPHA))
                                .backdrop_blur(px(BACKDROP_BLUR))
                                .occlude()
                                .on_click(move |_event, window, cx| backdrop_close(window, cx)),
                        )
                    })
                    .child(panel),
            ),
        )
        .with_priority(DRAWER_PRIORITY)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_follow_ui_web() {
        assert_eq!(drawer_extent(SizeValue::Size(Size::Sm)), 240.0);
        assert_eq!(drawer_extent(SizeValue::Size(Size::Md)), 320.0);
        assert_eq!(drawer_extent(SizeValue::Size(Size::Lg)), 360.0);
    }

    #[test]
    fn closed_drawers_sit_just_past_their_edge() {
        assert_eq!(
            hidden_drawer_offset(DrawerAnchor::Left, 320.0),
            (-320.0, 0.0)
        );
        assert_eq!(
            hidden_drawer_offset(DrawerAnchor::Bottom, 240.0),
            (0.0, 240.0)
        );
    }
}
