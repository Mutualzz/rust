use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, FocusHandle, KeyDownEvent, Pixels, Window, anchored,
    deferred, div, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, PaperVariant, Size, SizeValue, SurfaceRole,
    TypographyColor, TypographyColorValue, resolve_size,
};

use crate::paper::{PaperProps, paper};
use crate::tooltip::TooltipPlacement;

const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_PRIORITY: usize = 3;
const VIEWPORT_GUTTER: f32 = 16.0;
const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;

pub type PopoverOpenChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopoverPlacement {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopoverAlign {
    Start,
    #[default]
    Center,
    End,
}

impl PopoverPlacement {
    fn tooltip_placement(self, align: PopoverAlign) -> TooltipPlacement {
        match (self, align) {
            (Self::Top, PopoverAlign::Start) => TooltipPlacement::TopStart,
            (Self::Top, PopoverAlign::Center) => TooltipPlacement::Top,
            (Self::Top, PopoverAlign::End) => TooltipPlacement::TopEnd,
            (Self::Bottom, PopoverAlign::Start) => TooltipPlacement::BottomStart,
            (Self::Bottom, PopoverAlign::Center) => TooltipPlacement::Bottom,
            (Self::Bottom, PopoverAlign::End) => TooltipPlacement::BottomEnd,
            (Self::Left, PopoverAlign::Start) => TooltipPlacement::LeftStart,
            (Self::Left, PopoverAlign::Center) => TooltipPlacement::Left,
            (Self::Left, PopoverAlign::End) => TooltipPlacement::LeftEnd,
            (Self::Right, PopoverAlign::Start) => TooltipPlacement::RightStart,
            (Self::Right, PopoverAlign::Center) => TooltipPlacement::Right,
            (Self::Right, PopoverAlign::End) => TooltipPlacement::RightEnd,
        }
    }
}

pub fn best_popover_placement(
    trigger: Bounds<Pixels>,
    content: gpui::Size<Pixels>,
    viewport: gpui::Size<Pixels>,
) -> PopoverPlacement {
    let offset = px(POPOVER_OFFSET);
    if viewport.height - trigger.bottom() >= content.height + offset {
        PopoverPlacement::Bottom
    } else if trigger.top() >= content.height + offset {
        PopoverPlacement::Top
    } else if viewport.width - trigger.right() >= content.width + offset {
        PopoverPlacement::Right
    } else if trigger.left() >= content.width + offset {
        PopoverPlacement::Left
    } else {
        PopoverPlacement::Bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopoverProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: PaperVariant,
    pub elevation: i8,
    pub size: SizeValue,
    pub surface_role: SurfaceRole,
    pub placement: Option<PopoverPlacement>,
    pub align: PopoverAlign,
    pub close_on_click_outside: bool,
    pub close_on_interact: bool,
    pub full_width: bool,
    pub padding: Pixels,
    pub border_radius: Pixels,
    pub priority: usize,
}

impl Default for PopoverProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            text_color: TypographyColorValue::Theme(TypographyColor::Primary),
            variant: PaperVariant::Elevation,
            elevation: 0,
            size: SizeValue::Size(Size::Md),
            surface_role: SurfaceRole::Overlay(OverlaySurfaceRole::Popover),
            placement: None,
            align: PopoverAlign::Center,
            close_on_click_outside: true,
            close_on_interact: false,
            full_width: false,
            padding: px(0.0),
            border_radius: px(POPOVER_RADIUS),
            priority: POPOVER_PRIORITY,
        }
    }
}

struct PopoverState {
    open: bool,
    was_open: bool,
    trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    content_size: Rc<Cell<Option<gpui::Size<Pixels>>>>,
    content_focus: FocusHandle,
    return_focus: Option<FocusHandle>,
}

#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    props: PopoverProps,
    trigger: Option<AnyElement>,
    keyboard_radius: Option<Pixels>,
    content: Vec<AnyElement>,
    open: Option<bool>,
    on_open_change: Option<PopoverOpenChangeHandler>,
}

impl Popover {
    pub fn new(id: impl Into<ElementId>, props: PopoverProps) -> Self {
        Self {
            id: id.into(),
            props,
            trigger: None,
            keyboard_radius: None,
            content: Vec::new(),
            open: None,
            on_open_change: None,
        }
    }

    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    pub fn keyboard_trigger(mut self, radius: Pixels) -> Self {
        self.keyboard_radius = Some(radius);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| PopoverState {
            open: false,
            was_open: false,
            trigger_bounds: Rc::default(),
            content_size: Rc::default(),
            content_focus: cx.focus_handle(),
            return_focus: None,
        });
        let controlled = self.open.is_some();
        let open = self.open.unwrap_or(state.read(cx).open);
        let focus_handle = state.read(cx).content_focus.clone();
        if open != state.read(cx).was_open {
            if open {
                let previous = window.focused(cx);
                window.focus(&focus_handle, cx);
                state.update(cx, |state, _cx| {
                    state.was_open = true;
                    state.return_focus = previous;
                });
            } else {
                state.update(cx, |state, _cx| {
                    state.was_open = false;
                    state.content_size.set(None);
                });
            }
        }

        let set_open: PopoverOpenChangeHandler = {
            let state = state.clone();
            let handler = self.on_open_change.clone();
            Rc::new(move |next, window, cx| {
                if controlled {
                    if let Some(handler) = &handler {
                        handler(next, window, cx);
                    }
                } else {
                    state.update(cx, |state, cx| {
                        state.open = next;
                        cx.notify();
                    });
                }
            })
        };

        let trigger_bounds = state.read(cx).trigger_bounds.clone();
        let content_size = state.read(cx).content_size.clone();
        let floating = open
            .then(|| trigger_bounds.get())
            .flatten()
            .map(|anchor_bounds| {
                let (placement, measured) = match (props.placement, content_size.get()) {
                    (Some(placement), _) => (placement, true),
                    (None, Some(size)) => (
                        best_popover_placement(anchor_bounds, size, window.viewport_size()),
                        true,
                    ),
                    (None, None) => (PopoverPlacement::Bottom, false),
                };
                if !measured {
                    window.request_animation_frame();
                }
                let position = placement
                    .tooltip_placement(props.align)
                    .floating_position(px(POPOVER_OFFSET));
                let font_size = resolve_size(
                    props.size,
                    SMALL_FONT_SIZE,
                    MEDIUM_FONT_SIZE,
                    LARGE_FONT_SIZE,
                );
                let max_width = window.viewport_size().width - px(VIEWPORT_GUTTER);
                let escape_close = set_open.clone();
                let interact_close = set_open.clone();
                let outside_close = set_open.clone();
                let return_state = state.clone();
                let outside_trigger_bounds = trigger_bounds.clone();
                let size_cell = content_size.clone();
                let surface = paper(
                    PaperProps {
                        color: props.color,
                        text_color: props.text_color,
                        variant: props.variant,
                        elevation: props.elevation,
                        surface_role: Some(props.surface_role),
                    },
                    cx,
                )
                .id("popover-content")
                .track_focus(&focus_handle)
                .rounded(props.border_radius)
                .p(props.padding)
                .text_size(px(font_size))
                .max_w(max_width)
                .occlude()
                .when(!measured, |surface| surface.invisible())
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key != "escape" {
                        return;
                    }
                    cx.stop_propagation();
                    escape_close(false, window, cx);
                    let previous = return_state.update(cx, |state, _cx| state.return_focus.take());
                    if let Some(previous) = previous {
                        window.focus(&previous, cx);
                    }
                })
                .when(props.close_on_interact, |surface| {
                    surface.on_click(move |_event, window, cx| interact_close(false, window, cx))
                })
                .when(props.close_on_click_outside, |surface| {
                    surface.on_mouse_down_out(move |event, window, cx| {
                        let on_trigger = outside_trigger_bounds
                            .get()
                            .is_some_and(|bounds| bounds.contains(&event.position));
                        if !on_trigger {
                            outside_close(false, window, cx);
                        }
                    })
                })
                .child(crate::occluder::occluder())
                .children(self.content);
                deferred(
                    anchored()
                        .attach(anchor_bounds, position.target_corner)
                        .anchor(position.anchor)
                        .offset(position.offset)
                        .snap_to_window()
                        .child(
                            div()
                                .on_children_prepainted(move |children_bounds, _window, _cx| {
                                    size_cell
                                        .set(children_bounds.first().map(|bounds| bounds.size));
                                })
                                .child(surface),
                        ),
                )
                .with_priority(props.priority)
            });

        let toggle = set_open;
        let key_toggle = toggle.clone();
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                trigger_bounds.set(children_bounds.first().copied());
            })
            .when(props.full_width, |root| root.w_full())
            .child(
                div()
                    .id(self.id)
                    .relative()
                    .flex()
                    .when(props.full_width, |trigger| trigger.w_full())
                    .on_click(move |_event, window, cx| toggle(!open, window, cx))
                    .children(self.trigger)
                    .children(self.keyboard_radius.map(|radius| {
                        crate::KeyTarget::new("popover-trigger-key")
                            .radius(radius)
                            .on_click(move |_event, window, cx| key_toggle(!open, window, cx))
                    })),
            )
            .children(floating)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    fn trigger_at(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(100.0), px(30.0)))
    }

    #[test]
    fn prefers_below_then_above_then_the_sides() {
        let viewport = size(px(800.0), px(600.0));
        let content = size(px(200.0), px(100.0));
        assert_eq!(
            best_popover_placement(trigger_at(300.0, 100.0), content, viewport),
            PopoverPlacement::Bottom
        );
        assert_eq!(
            best_popover_placement(trigger_at(300.0, 500.0), content, viewport),
            PopoverPlacement::Top
        );
        let tall = size(px(200.0), px(560.0));
        assert_eq!(
            best_popover_placement(trigger_at(20.0, 300.0), tall, viewport),
            PopoverPlacement::Right
        );
        assert_eq!(
            best_popover_placement(trigger_at(680.0, 300.0), tall, viewport),
            PopoverPlacement::Left
        );
    }

    #[test]
    fn falls_back_to_below_when_nothing_fits() {
        let viewport = size(px(300.0), px(300.0));
        let huge = size(px(400.0), px(400.0));
        assert_eq!(
            best_popover_placement(trigger_at(100.0, 100.0), huge, viewport),
            PopoverPlacement::Bottom
        );
    }

    #[test]
    fn align_maps_to_the_matching_corner() {
        assert_eq!(
            PopoverPlacement::Left.tooltip_placement(PopoverAlign::End),
            TooltipPlacement::LeftEnd
        );
        assert_eq!(
            PopoverPlacement::Bottom.tooltip_placement(PopoverAlign::Start),
            TooltipPlacement::BottomStart
        );
    }
}
