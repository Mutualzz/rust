use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, MouseButton, Pixels, Point, SharedString, Size, div, prelude::*,
    px, rems,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, PaperProps, PaperVariant, Slider,
    SliderProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    Color, Size as ComponentSize, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use crate::components::paper::paper;
use crate::overlay::types::{
    MAX_OVERLAY_OPACITY_PERCENT, MIN_OVERLAY_OPACITY_PERCENT, OVERLAY_OPACITY_STEP_PERCENT,
    OverlayPosition,
};
use crate::stores::app_store::AppStore;

const PLACEHOLDER_ICON_SIZE: f32 = 24.0;
const PLACEHOLDER_RADIUS: f32 = 8.0;
const PLACEHOLDER_ELEVATION: i8 = 2;
const AREA_INSET: f32 = 4.0;
const HEADER_RADIUS: f32 = 8.0;
const HEADER_ELEVATION: i8 = 2;
const SETTINGS_WIDTH_REMS: f32 = 14.0;

struct DragStart {
    pointer: Point<Pixels>,
    position: OverlayPosition,
}

pub struct DraggableState {
    widget_id: &'static str,
    title_key: &'static str,
    default_position: OverlayPosition,
    default_pinned: bool,
    position: OverlayPosition,
    pinned: bool,
    opacity_percent: f32,
    settings_open: bool,
    area_size: Option<Size<Pixels>>,
    widget_size: Option<Size<Pixels>>,
    drag: Option<DragStart>,
}

pub type SharedDraggableState = Rc<RefCell<DraggableState>>;

impl DraggableState {
    pub fn new(
        widget_id: &'static str,
        title_key: &'static str,
        default_position: OverlayPosition,
        default_pinned: bool,
        cx: &App,
    ) -> Self {
        let store = cx.global::<AppStore>();
        Self {
            widget_id,
            title_key,
            default_position,
            default_pinned,
            position: store.overlay_position(widget_id, default_position),
            pinned: store.overlay_pinned(widget_id, default_pinned),
            opacity_percent: store.overlay_opacity_percent(widget_id),
            settings_open: false,
            area_size: None,
            widget_size: None,
            drag: None,
        }
    }

    pub fn shared(
        widget_id: &'static str,
        title_key: &'static str,
        default_position: OverlayPosition,
        default_pinned: bool,
        cx: &App,
    ) -> SharedDraggableState {
        Rc::new(RefCell::new(Self::new(
            widget_id,
            title_key,
            default_position,
            default_pinned,
            cx,
        )))
    }

    pub fn reset(&mut self) {
        self.position = self.default_position;
        self.pinned = self.default_pinned;
        self.opacity_percent = MAX_OVERLAY_OPACITY_PERCENT;
        self.settings_open = false;
        self.drag = None;
    }

    fn toggle_pinned(&mut self) -> (&'static str, bool) {
        self.pinned = !self.pinned;
        (self.widget_id, self.pinned)
    }

    fn free_space(&self) -> (f32, f32) {
        let (Some(area), Some(widget)) = (self.area_size, self.widget_size) else {
            return (0.0, 0.0);
        };
        (
            f32::from(area.width - widget.width),
            f32::from(area.height - widget.height),
        )
    }

    fn offset(&self) -> (f32, f32) {
        let (max_x, max_y) = self.free_space();
        (
            self.position.x_ratio * max_x.max(0.0),
            self.position.y_ratio * max_y.max(0.0),
        )
    }

    pub fn drag_to(&mut self, pointer: Point<Pixels>) -> bool {
        let Some(start) = self.drag.as_ref() else {
            return false;
        };
        let (max_x, max_y) = self.free_space();
        let next_ratio = |start_ratio: f32, max: f32, delta: f32| {
            if max > 0.0 {
                ((start_ratio * max + delta) / max).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.position = OverlayPosition::new(
            next_ratio(
                start.position.x_ratio,
                max_x,
                f32::from(pointer.x - start.pointer.x),
            ),
            next_ratio(
                start.position.y_ratio,
                max_y,
                f32::from(pointer.y - start.pointer.y),
            ),
        );
        true
    }

    pub fn finish_drag(&mut self) -> Option<(&'static str, OverlayPosition)> {
        self.drag.take()?;
        Some((self.widget_id, self.position))
    }
}

pub fn no_drag() -> Div {
    div().on_mouse_down(MouseButton::Left, |_event, _window, cx| {
        cx.stop_propagation();
    })
}

fn header_button(
    id: SharedString,
    icon: Icon,
    label: String,
    variant: Variant,
    color: Color,
    on_click: impl Fn(&mut gpui::Window, &mut App) + 'static,
) -> Div {
    no_drag().child(
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            TooltipProps {
                placement: TooltipPlacement::Bottom,
                ..crate::components::tooltip::props(label.clone())
            },
        )
        .child(
            IconButton::new(
                id,
                icon,
                IconButtonProps {
                    variant,
                    color: ButtonColor::from(color),
                    size: SizeValue::Size(ComponentSize::Sm),
                    ..IconButtonProps::default()
                },
            )
            .aria_label(SharedString::from(label))
            .on_click(move |_event, window, cx| on_click(window, cx)),
        ),
    )
}

fn widget_header(state: &SharedDraggableState, cx: &App) -> AnyElement {
    let (widget_id, title_key, pinned, settings_open) = {
        let state = state.borrow();
        (
            state.widget_id,
            state.title_key,
            state.pinned,
            state.settings_open,
        )
    };
    let muted = cx.theme().typography.colors.muted;
    let press_state = state.clone();
    let settings_state = state.clone();
    let pin_state = state.clone();
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: HEADER_ELEVATION,
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("overlay-header-{widget_id}")))
    .rounded(px(HEADER_RADIUS))
    .px(theme_spacing(1.0))
    .py(theme_spacing(0.5))
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.0))
    .cursor_grab()
    .user_select_none()
    .aria_label(SharedString::from(t("chat:overlay.moveWidget")))
    .on_mouse_down(MouseButton::Left, move |event, window, _cx| {
        window.prevent_text_selection();
        let mut state = press_state.borrow_mut();
        let position = state.position;
        state.drag = Some(DragStart {
            pointer: event.position,
            position,
        });
    })
    .child(
        Icon::new(IconName::DotsSixVertical)
            .weight(Weight::Bold)
            .color(muted),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .typography(TypographyLevel::LabelSm)
            .child(t(title_key)),
    )
    .child(header_button(
        SharedString::from(format!("overlay-settings-{widget_id}")),
        Icon::new(IconName::Gear).weight(Weight::Fill),
        t("chat:overlay.widgetSettings"),
        if settings_open {
            Variant::Soft
        } else {
            Variant::Plain
        },
        Color::Neutral,
        move |window, _cx| {
            let mut state = settings_state.borrow_mut();
            state.settings_open = !state.settings_open;
            window.refresh();
        },
    ))
    .child(header_button(
        SharedString::from(format!("overlay-pin-{widget_id}")),
        Icon::new(IconName::PushPin).weight(if pinned {
            Weight::Fill
        } else {
            Weight::Regular
        }),
        if pinned {
            t("chat:overlay.unpin")
        } else {
            t("chat:overlay.pin")
        },
        if pinned {
            Variant::Solid
        } else {
            Variant::Plain
        },
        if pinned {
            Color::Primary
        } else {
            Color::Neutral
        },
        move |window, cx| {
            let (widget_id, pinned) = pin_state.borrow_mut().toggle_pinned();
            cx.update_global::<AppStore, _>(|store, _cx| {
                store.set_overlay_pinned(widget_id, pinned);
            });
            window.refresh();
        },
    ))
    .into_any_element()
}

fn widget_settings(state: &SharedDraggableState, cx: &App) -> AnyElement {
    let (widget_id, opacity_percent) = {
        let state = state.borrow();
        (state.widget_id, state.opacity_percent)
    };
    let muted = cx.theme().typography.colors.muted;
    let change_state = state.clone();
    let commit_state = state.clone();
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: HEADER_ELEVATION,
            ..PaperProps::default()
        },
        cx,
    )
    .w(rems(SETTINGS_WIDTH_REMS))
    .rounded(px(HEADER_RADIUS))
    .p(theme_spacing(2.0))
    .flex_col()
    .gap(theme_spacing(1.0))
    .child(
        div()
            .flex()
            .flex_row()
            .justify_between()
            .child(
                div()
                    .typography(TypographyLevel::LabelSm)
                    .child(t("chat:overlay.opacity")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(format!("{}%", opacity_percent.round() as i32)),
            ),
    )
    .child(
        Slider::new(
            SharedString::from(format!("overlay-opacity-{widget_id}")),
            SliderProps {
                min: MIN_OVERLAY_OPACITY_PERCENT,
                max: MAX_OVERLAY_OPACITY_PERCENT,
                step: OVERLAY_OPACITY_STEP_PERCENT,
                ..SliderProps::default()
            },
            opacity_percent,
        )
        .on_change(move |value, window, _cx| {
            change_state.borrow_mut().opacity_percent = value;
            window.refresh();
        })
        .on_change_committed(move |value, window, cx| {
            let widget_id = {
                let mut state = commit_state.borrow_mut();
                state.opacity_percent = value;
                state.widget_id
            };
            cx.update_global::<AppStore, _>(|store, _cx| {
                store.set_overlay_opacity_percent(widget_id, value);
            });
            window.refresh();
        }),
    )
    .into_any_element()
}

fn changed(previous: Option<Size<Pixels>>, next: Size<Pixels>) -> bool {
    previous != Some(next)
}

pub struct OverlayDraggableProps {
    pub interactive: bool,
    pub is_empty: bool,
    pub placeholder_icon: IconName,
}

pub fn overlay_draggable(
    state: &SharedDraggableState,
    props: OverlayDraggableProps,
    content: AnyElement,
    cx: &App,
) -> Option<AnyElement> {
    let OverlayDraggableProps {
        interactive,
        is_empty,
        placeholder_icon,
    } = props;
    if !interactive && (is_empty || !state.borrow().pinned) {
        return None;
    }
    let (left, top) = state.borrow().offset();
    let (widget_id, opacity_percent, settings_open) = {
        let state = state.borrow();
        (state.widget_id, state.opacity_percent, state.settings_open)
    };
    let area_state = state.clone();
    let widget_state = state.clone();
    let body = if is_empty {
        paper(
            PaperProps {
                variant: PaperVariant::Outlined,
                elevation: PLACEHOLDER_ELEVATION,
                ..PaperProps::default()
            },
            cx,
        )
        .border_dashed()
        .rounded(px(PLACEHOLDER_RADIUS))
        .p(theme_spacing(2.0))
        .child(Icon::new(placeholder_icon).size(px(PLACEHOLDER_ICON_SIZE)))
        .into_any_element()
    } else {
        content
    };
    let widget = div()
        .id(widget_id)
        .absolute()
        .left(px(left))
        .top(px(top))
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .when(interactive, |widget| widget.child(widget_header(state, cx)))
        .when(interactive && settings_open, |widget| {
            widget.child(widget_settings(state, cx))
        })
        .child(
            div()
                .opacity(opacity_percent / MAX_OVERLAY_OPACITY_PERCENT)
                .child(body),
        );
    let area = div()
        .absolute()
        .top(theme_spacing(AREA_INSET))
        .left(theme_spacing(AREA_INSET))
        .right(theme_spacing(AREA_INSET))
        .bottom(theme_spacing(AREA_INSET))
        .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, window, _cx| {
            let Some(bounds) = children.first() else {
                return;
            };
            let mut state = widget_state.borrow_mut();
            if changed(state.widget_size, bounds.size) {
                state.widget_size = Some(bounds.size);
                window.refresh();
            }
        })
        .child(widget);
    Some(
        div()
            .absolute()
            .inset_0()
            .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, window, _cx| {
                let Some(bounds) = children.first() else {
                    return;
                };
                let mut state = area_state.borrow_mut();
                if changed(state.area_size, bounds.size) {
                    state.area_size = Some(bounds.size);
                    window.refresh();
                }
            })
            .child(area)
            .into_any_element(),
    )
}
