mod types;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, ElementId, MouseMoveEvent, Pixels, Point, Task, Window,
    anchored, deferred, div, prelude::*, px, relative, size,
};
use mutualzz_ui_core::{OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

pub use types::{TooltipPlacement, TooltipProps};

use crate::paper::{PaperProps, paper};
use crate::typography::StyledTypography;
use crate::use_theme::ActiveTheme;

const VIEWPORT_PADDING: f32 = 8.0;
const TOOLTIP_PRIORITY: usize = 100;
const UNSTYLED_LINE_HEIGHT: f32 = 1.2;

struct TooltipState {
    open: bool,
    target_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    cursor: Option<Point<Pixels>>,
    pending_change: Option<Task<()>>,
}

pub fn floating_target(
    element_bounds: Bounds<Pixels>,
    cursor: Option<Point<Pixels>>,
    follow_cursor: bool,
) -> Bounds<Pixels> {
    match cursor.filter(|_| follow_cursor) {
        Some(position) => Bounds::new(position, size(px(0.0), px(0.0))),
        None => element_bounds,
    }
}

impl TooltipState {
    fn schedule(&mut self, open: bool, delay: Duration, cx: &mut Context<Self>) {
        self.pending_change = Some(cx.spawn(async move |state, cx| {
            cx.background_executor().timer(delay).await;
            let _ = state.update(cx, |state, cx| {
                if state.open != open {
                    state.open = open;
                    cx.notify();
                }
            });
        }));
    }
}

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    props: TooltipProps,
    child: Option<AnyElement>,
    grow: bool,
}

impl Tooltip {
    pub fn new(id: impl Into<ElementId>, props: TooltipProps) -> Self {
        Self {
            id: id.into(),
            props,
            child: None,
            grow: false,
        }
    }

    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let default_open = props.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| TooltipState {
            open: default_open,
            target_bounds: Rc::default(),
            cursor: None,
            pending_change: None,
        });
        let open = props.open.unwrap_or(state.read(cx).open);
        let target_bounds = state.read(cx).target_bounds.clone();
        let cursor = state.read(cx).cursor;

        let floating = (open && !props.title.is_empty())
            .then(|| target_bounds.get())
            .flatten()
            .map(|element_bounds| {
                let target = floating_target(element_bounds, cursor, props.follow_cursor);
                let position = props.placement.floating_position(props.offset);
                let text_color = cx.theme().typography.colors.primary;
                let surface = if props.unstyled {
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(text_color)
                        .line_height(relative(UNSTYLED_LINE_HEIGHT))
                        .whitespace_nowrap()
                        .child(crate::occluder::occluder())
                        .child(props.title.clone())
                        .into_any_element()
                } else {
                    paper(
                        PaperProps {
                            variant: props.paper_variant,
                            elevation: props.elevation,
                            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Tooltip)),
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .p(theme_spacing(2.0))
                    .rounded(props.border_radius)
                    .when_some(props.border_color, |surface, border_color| {
                        surface.border_1().border_color(border_color)
                    })
                    .when(props.disable_shadow, |surface| surface.shadow_none())
                    .child(crate::occluder::occluder())
                    .child(
                        div()
                            .typography(props.typography_level)
                            .text_color(text_color)
                            .whitespace_nowrap()
                            .child(props.title.clone()),
                    )
                    .into_any_element()
                };
                deferred(
                    anchored()
                        .attach(target, position.target_corner)
                        .anchor(position.anchor)
                        .offset(position.offset)
                        .snap_to_window_with_margin(px(VIEWPORT_PADDING))
                        .child(surface),
                )
                .with_priority(TOOLTIP_PRIORITY)
            });

        let bounds_cell = target_bounds;
        let enter_delay = props.enter_delay;
        let leave_delay = props.leave_delay;
        let cursor_state = state.clone();

        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                bounds_cell.set(children_bounds.first().copied());
            })
            .id(self.id)
            .when(self.grow, |wrapper| wrapper.flex().flex_1())
            .when(!props.disable_hover_listener, |wrapper| {
                wrapper.on_hover(move |hovered, _window, cx| {
                    let hovered = *hovered;
                    state.update(cx, |state, cx| {
                        let delay = if hovered { enter_delay } else { leave_delay };
                        state.schedule(hovered, delay, cx);
                    });
                })
            })
            .when(props.follow_cursor, |wrapper| {
                wrapper.on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                    cursor_state.update(cx, |state, cx| {
                        state.cursor = Some(event.position);
                        cx.notify();
                    });
                })
            })
            .children(self.child)
            .children(floating)
    }
}
