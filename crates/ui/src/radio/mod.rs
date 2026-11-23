use gpui::{AnyElement, App, Div, ElementId, SharedString, Window, div, prelude::*, px};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, Variant, resolve_size};

use crate::checkbox::resolve_checkbox_styles;
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 12.0;
const MEDIUM_SIZE: f32 = 16.0;
const LARGE_SIZE: f32 = 20.0;
const ICON_RATIO: f32 = 0.5;
const DOT_RATIO: f32 = 16.0 / 24.0;
const LABEL_GAP_RATIO: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;
const GROUP_SPACING: f32 = 8.0;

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

impl RenderOnce for Radio {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let size = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let styles = resolve_checkbox_styles(cx.theme(), props.color, props.variant, false);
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
        let on_select = self.on_select;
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
            .when(!props.disabled, |root| root.cursor_pointer())
            .child(control)
            .children(
                self.label
                    .map(|label| div().ml(px(size * LABEL_GAP_RATIO)).child(label)),
            )
            .when_some(on_select.filter(|_| !props.disabled), |root, on_select| {
                root.on_click(move |_event, window, cx| on_select(window, cx))
            })
    }
}

pub fn radio_group(horizontal: bool, disabled: bool, radios: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .when(horizontal, |group| group.flex_row())
        .when(!horizontal, |group| group.flex_col())
        .gap(px(GROUP_SPACING))
        .when(disabled, |group| group.opacity(DISABLED_OPACITY))
        .children(radios)
}
