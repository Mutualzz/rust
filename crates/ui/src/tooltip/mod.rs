mod types;

use std::cell::RefCell;
use std::collections::HashSet;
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
    target_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    hovered_fragments: HashSet<usize>,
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

fn union_bounds(fragments: &[Option<Bounds<Pixels>>]) -> Option<Bounds<Pixels>> {
    fragments
        .iter()
        .flatten()
        .copied()
        .reduce(|union, bounds| union.union(&bounds))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooltipFragment {
    pub index: usize,
    pub count: usize,
}

type TooltipOpenChangeHandler = Rc<dyn Fn(bool, &mut App)>;

impl TooltipState {
    fn schedule(
        &mut self,
        open: bool,
        delay: Duration,
        on_open_change: Option<TooltipOpenChangeHandler>,
        cx: &mut Context<Self>,
    ) {
        self.pending_change = Some(cx.spawn(async move |state, cx| {
            cx.background_executor().timer(delay).await;
            let _ = state.update(cx, |state, cx| {
                if state.open != open {
                    state.open = open;
                    cx.notify();
                    if let Some(on_open_change) = &on_open_change {
                        on_open_change(open, cx);
                    }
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
    content: Option<AnyElement>,
    on_open_change: Option<TooltipOpenChangeHandler>,
    grow: bool,
    fragment: TooltipFragment,
}

impl Tooltip {
    pub fn new(id: impl Into<ElementId>, props: TooltipProps) -> Self {
        Self {
            id: id.into(),
            props,
            child: None,
            content: None,
            on_open_change: None,
            grow: false,
            fragment: TooltipFragment { index: 0, count: 1 },
        }
    }

    pub fn fragment(mut self, fragment: TooltipFragment) -> Self {
        self.fragment = fragment;
        self
    }

    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    pub fn on_open_change(mut self, handler: impl Fn(bool, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let TooltipFragment { index, count } = self.fragment;
        let default_open = props.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| TooltipState {
            open: default_open,
            target_bounds: Rc::default(),
            hovered_fragments: HashSet::new(),
            cursor: None,
            pending_change: None,
        });
        let open = props.open.unwrap_or(state.read(cx).open);
        let target_bounds = state.read(cx).target_bounds.clone();
        let cursor = state.read(cx).cursor;

        let content = self.content;
        let has_label = content.is_some() || !props.title.is_empty();
        let floating = (open && has_label && index == 0)
            .then(|| union_bounds(&target_bounds.borrow()))
            .flatten()
            .map(|element_bounds| {
                let target = floating_target(element_bounds, cursor, props.follow_cursor);
                let position = props.placement.floating_position(props.offset);
                let text_color = cx.theme().typography.colors.primary;
                let label = match content {
                    Some(content) => div().child(content),
                    None => div().whitespace_nowrap().child(props.title.clone()),
                };
                let surface = if props.unstyled {
                    label
                        .typography(TypographyLevel::BodyMd)
                        .text_color(text_color)
                        .line_height(relative(UNSTYLED_LINE_HEIGHT))
                        .child(crate::occluder::occluder())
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
                        label
                            .typography(props.typography_level)
                            .text_color(text_color),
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

        let element_id = if index == 0 {
            self.id
        } else {
            (self.id, index.to_string()).into()
        };
        let bounds_cell = target_bounds;
        let enter_delay = props.enter_delay;
        let leave_delay = props.leave_delay;
        let cursor_state = state.clone();
        let on_open_change = self.on_open_change;

        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                let mut fragments = bounds_cell.borrow_mut();
                fragments.resize(count, None);
                if let Some(fragment) = fragments.get_mut(index) {
                    *fragment = children_bounds.first().copied();
                }
            })
            .id(element_id)
            .when(self.grow, |wrapper| wrapper.flex().flex_1())
            .when(!props.disable_hover_listener, |wrapper| {
                wrapper.on_hover(move |hovered, _window, cx| {
                    let hovered = *hovered;
                    state.update(cx, |state, cx| {
                        if hovered {
                            state.hovered_fragments.insert(index);
                        } else {
                            state.hovered_fragments.remove(&index);
                        }
                        state.hovered_fragments.retain(|fragment| *fragment < count);
                        let open = !state.hovered_fragments.is_empty();
                        let delay = if open { enter_delay } else { leave_delay };
                        state.schedule(open, delay, on_open_change.clone(), cx);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_anchor_to_the_box_around_them() {
        let bounds = |left: f32, top: f32| {
            Bounds::new(gpui::point(px(left), px(top)), size(px(10.0), px(10.0)))
        };
        assert_eq!(
            union_bounds(&[Some(bounds(90.0, 0.0)), None, Some(bounds(0.0, 20.0))]),
            Some(Bounds::new(
                gpui::point(px(0.0), px(0.0)),
                size(px(100.0), px(30.0))
            ))
        );
        assert_eq!(union_bounds(&[None]), None);
    }
}
