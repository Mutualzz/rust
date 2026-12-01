mod helpers;

pub use helpers::{
    SwitchDimensions, SwitchTrackStyles, resolve_switch_dimensions, resolve_switch_track_styles,
};

use gpui::{
    App, BoxShadow, CursorStyle, ElementId, SharedString, Window, div, hsla, point, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, Shape, ShapeValue, Size, SizeValue, Variant, resolve_shape_value,
};

use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const DISABLED_OPACITY: f32 = 0.5;
const THUMB_SHADOW_ALPHA: f32 = 0.25;
const TRACK_BORDER: f32 = 1.0;
const LABEL_GAP_EM: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub checked: bool,
    pub disabled: bool,
}

impl Default for SwitchProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Md),
            checked: false,
            disabled: false,
        }
    }
}

const FOCUS_RING_WIDTH: f32 = 3.0;

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    props: SwitchProps,
    label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, props: SwitchProps) -> Self {
        Self {
            id: id.into(),
            props,
            label: None,
            on_change: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let dimensions = resolve_switch_dimensions(props.size);
        let styles =
            resolve_switch_track_styles(cx.theme(), props.color, props.variant, props.checked);
        let has_border = styles.border_color.is_some();
        let border = if has_border { TRACK_BORDER } else { 0.0 };
        let travel = dimensions.width - dimensions.thumb - dimensions.padding * 2.0;
        let checked = props.checked;
        let on_click: Option<crate::focus_target::ClickHandler> = self
            .on_change
            .filter(|_on_change| !props.disabled)
            .map(|on_change| {
                std::rc::Rc::new(
                    move |_event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        on_change(!checked, window, cx)
                    },
                ) as crate::focus_target::ClickHandler
            });
        let focus_target = on_click
            .is_some()
            .then(|| FocusTarget::new(&self.id, window, cx));
        let ring_color = resolve_switch_track_styles(cx.theme(), props.color, props.variant, true)
            .background
            .unwrap_or(cx.theme().typography.colors.primary);
        let focus_ring = focus_target
            .as_ref()
            .and_then(|target| target.ring(ring_color, FOCUS_RING_WIDTH));
        let group = SharedString::from(format!("switch-{}", self.id));
        let track_radius = resolve_shape_value(ShapeValue::Shape(Shape::Rounded));
        let hover_background = styles.hover_background;
        let active_background = styles.active_background;

        div()
            .id(self.id)
            .user_select_none()
            .group(group.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(gpui::rems(LABEL_GAP_EM))
            .cursor(if props.disabled {
                CursorStyle::OperationNotAllowed
            } else {
                CursorStyle::PointingHand
            })
            .when(props.disabled, |switch| switch.opacity(DISABLED_OPACITY))
            .child(
                div()
                    .id("switch-track")
                    .transition(crate::QUICK_TRANSITION, gpui::css_ease)
                    .relative()
                    .flex()
                    .items_center()
                    .w(px(dimensions.width))
                    .h(px(dimensions.height))
                    .p(px(dimensions.padding - border))
                    .rounded(px(track_radius))
                    .when_some(focus_ring, |track, ring| track.shadow(vec![ring]))
                    .when_some(styles.background, |track, background| track.bg(background))
                    .when_some(styles.border_color, |track, border_color| {
                        track.border(px(TRACK_BORDER)).border_color(border_color)
                    })
                    .when(!props.disabled, |track| {
                        track
                            .group_hover(group.clone(), move |track| track.bg(hover_background))
                            .group_active(group.clone(), move |track| track.bg(active_background))
                    })
                    .child(
                        div()
                            .flex_none()
                            .size(px(dimensions.thumb))
                            .rounded(px(dimensions.thumb))
                            .bg(styles.thumb_color)
                            .when(checked, |thumb| thumb.ml(px(travel)))
                            .shadow(vec![BoxShadow {
                                color: hsla(0.0, 0.0, 0.0, THUMB_SHADOW_ALPHA),
                                offset: point(px(0.0), px(1.0)),
                                blur_radius: px(2.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }]),
                    ),
            )
            .children(self.label)
            .when_some(on_click.clone(), |switch, on_click| {
                switch.on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .children(
                focus_target
                    .zip(on_click)
                    .map(|(target, on_click)| target.element(on_click)),
            )
    }
}
