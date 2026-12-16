use gpui::{AnyElement, App, Div, ElementId, SharedString, Window, div, prelude::*, px};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, Variant, resolve_size, theme_spacing};

use crate::checkbox::resolve_checkbox_styles;
use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 12.0;
const MEDIUM_SIZE: f32 = 16.0;
const LARGE_SIZE: f32 = 20.0;
const ICON_RATIO: f32 = 0.5;
const DOT_RATIO: f32 = 16.0 / 24.0;
const LABEL_GAP_RATIO: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;
const GROUP_SPACING: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub checked: bool,
    pub disabled: bool,
}

impl Default for RadioProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Md),
            checked: false,
            disabled: false,
        }
    }
}

type SelectHandler = Box<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Radio {
    id: ElementId,
    props: RadioProps,
    label: Option<SharedString>,
    on_select: Option<SelectHandler>,
}

impl Radio {
    pub fn new(id: impl Into<ElementId>, props: RadioProps) -> Self {
        Self {
            id: id.into(),
            props,
            label: None,
            on_select: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }
}

const FOCUS_RING_WIDTH: f32 = 3.0;

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let size = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let styles = resolve_checkbox_styles(cx.theme(), props.color, props.variant, false);
        let on_click: Option<crate::focus_target::ClickHandler> = self
            .on_select
            .filter(|_on_select| !props.disabled)
            .map(|on_select| {
                std::rc::Rc::new(
                    move |_event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        on_select(window, cx)
                    },
                ) as crate::focus_target::ClickHandler
            });
        let focus_target = on_click
            .is_some()
            .then(|| FocusTarget::new(&self.id, window, cx));
        let ring_color = resolve_checkbox_styles(cx.theme(), props.color, props.variant, true)
            .background
            .unwrap_or(styles.foreground);
        let focus_ring = focus_target
            .as_ref()
            .and_then(|target| target.ring(ring_color, FOCUS_RING_WIDTH));
        let control_group = SharedString::from(format!("radio-{:?}", self.id));
        let hover_background = styles.hover_background;
        let active_background = styles.active_background;
        let dot_size = size * ICON_RATIO * DOT_RATIO;
        let control = div()
            .id(ElementId::from((self.id.clone(), "control")))
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded_full()
            .border_1()
            .border_color(styles.border.unwrap_or(styles.foreground))
            .when_some(styles.background, |control, background| {
                control.bg(background)
            })
            .when_some(focus_ring, |control, ring| control.shadow(vec![ring]))
            .group_hover(control_group.clone(), move |style| {
                style.bg(hover_background)
            })
            .group_active(control_group.clone(), move |style| {
                style.bg(active_background)
            })
            .when(props.checked, |control| {
                control.child(
                    div()
                        .size(px(dot_size))
                        .rounded_full()
                        .bg(styles.foreground),
                )
            });
        div()
            .id(self.id)
            .user_select_none()
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .group(control_group)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .text_size(px(size))
            .when(props.disabled, |root| root.opacity(DISABLED_OPACITY))
            .map(|root| {
                if props.disabled {
                    root.cursor_not_allowed()
                } else {
                    root.cursor_pointer()
                }
            })
            .child(control)
            .children(
                self.label
                    .map(|label| div().ml(px(size * LABEL_GAP_RATIO)).child(label)),
            )
            .when_some(on_click.clone(), |root, on_click| {
                root.on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .children(
                focus_target
                    .zip(on_click)
                    .map(|(target, on_click)| target.element(on_click)),
            )
    }
}

pub fn radio_group(horizontal: bool, disabled: bool, radios: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .when(horizontal, |group| group.flex_row())
        .when(!horizontal, |group| group.flex_col())
        .gap(theme_spacing(GROUP_SPACING))
        .when(disabled, |group| group.opacity(DISABLED_OPACITY))
        .children(radios)
}
