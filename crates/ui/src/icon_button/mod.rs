mod helpers;
mod types;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Pixels, SharedString, Window, div,
    prelude::*, px, relative,
};
use gpui_phosphor::Icon;
use mutualzz_ui_core::{ColorValue, Size, SizeValue, Variant, resolve_shape_value, resolve_size};

pub use helpers::{IconButtonContainerStyles, resolve_icon_button_container_styles};
pub use types::IconButtonProps;

use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const SMALL_ICON_SIZE: f32 = 16.0;
const MEDIUM_ICON_SIZE: f32 = 20.0;
const LARGE_ICON_SIZE: f32 = 24.0;
const LINE_HEIGHT: f32 = 1.2;
const DISABLED_OPACITY: f32 = 0.5;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

enum IconButtonContent {
    Icon(Icon),
    Element(AnyElement),
}

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    content: IconButtonContent,
    props: IconButtonProps,
    on_click: Option<ClickHandler>,
    on_key_click: Option<ClickHandler>,
    fixed_size: Option<(Pixels, Pixels)>,
    grow: bool,
    aria_label: Option<SharedString>,
    cursor: Option<CursorStyle>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, props: IconButtonProps) -> Self {
        Self {
            id: id.into(),
            content: IconButtonContent::Icon(icon),
            props,
            on_click: None,
            on_key_click: None,
            fixed_size: None,
            grow: false,
            aria_label: None,
            cursor: None,
        }
    }

    pub fn with_content(
        id: impl Into<ElementId>,
        content: impl IntoElement,
        props: IconButtonProps,
    ) -> Self {
        Self {
            id: id.into(),
            content: IconButtonContent::Element(content.into_any_element()),
            props,
            on_click: None,
            on_key_click: None,
            fixed_size: None,
            grow: false,
            aria_label: None,
            cursor: None,
        }
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    pub fn on_key_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_key_click = Some(Box::new(handler));
        self
    }

    pub fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn fixed_size(mut self, size: Pixels) -> Self {
        self.fixed_size = Some((size, size));
        self
    }

    pub fn fixed_size_rect(mut self, width: Pixels, height: Pixels) -> Self {
        self.fixed_size = Some((width, height));
        self
    }

    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let on_click: Option<crate::focus_target::ClickHandler> = self
            .on_click
            .filter(|_handler| !props.disabled && !props.loading)
            .map(Rc::from);
        let key_click: Option<crate::focus_target::ClickHandler> = self
            .on_key_click
            .filter(|_handler| !props.disabled && !props.loading)
            .map(Rc::from)
            .or_else(|| on_click.clone());
        let focus_target = key_click
            .is_some()
            .then(|| FocusTarget::new(&self.id, window, cx));
        let outlines: Vec<gpui::BoxShadow> =
            crate::accessibility::high_contrast_outline(cx.theme())
                .into_iter()
                .chain(
                    focus_target
                        .as_ref()
                        .and_then(|target| target.button_ring(cx.theme().colors.primary)),
                )
                .collect();
        let styles = resolve_icon_button_container_styles(
            cx.theme(),
            props.color,
            props.text_color,
            props.variant,
            props.disabled || props.loading,
            props.selected,
        );
        let icon_size = resolve_size(
            props.size,
            SMALL_ICON_SIZE,
            MEDIUM_ICON_SIZE,
            LARGE_ICON_SIZE,
        );
        let radius = resolve_shape_value(props.shape);
        let loading = props.loading;
        let disabled = props.disabled || loading;
        let spinner_color = crate::button::resolve_button_color(props.color, cx.theme());

        div()
            .id(self.id)
            .when_some(self.aria_label, |button, label| {
                button.role(gpui::accesskit::Role::Button).aria_label(label)
            })
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(self.grow, |button| button.flex_1())
            .map(|button| match self.fixed_size {
                Some((width, height)) => button.w(width).h(height),
                None => button.p(props.padding),
            })
            .rounded(px(radius))
            .when(!outlines.is_empty(), |button| button.shadow(outlines))
            .text_size(px(icon_size))
            .line_height(relative(LINE_HEIGHT))
            .text_color(styles.text_color)
            .cursor(if disabled {
                CursorStyle::OperationNotAllowed
            } else {
                self.cursor.unwrap_or(CursorStyle::PointingHand)
            })
            .when_some(styles.background, |button, background| {
                button.bg(background)
            })
            .when_some(styles.border_color, |button, border_color| {
                button.border_1().border_color(border_color)
            })
            .when(disabled, |button| {
                button
                    .opacity(DISABLED_OPACITY)
                    .when_some(styles.disabled_background, |button, background| {
                        button.bg(background)
                    })
                    .when_some(styles.disabled_border_color, |button, border_color| {
                        button.border_color(border_color)
                    })
            })
            .when(!disabled, |button| {
                button
                    .hover(|style| {
                        let style = match styles.hover_background {
                            Some(background) => style.bg(background),
                            None => style,
                        };
                        match styles.hover_border_color {
                            Some(border_color) => style.border_color(border_color),
                            None => style,
                        }
                    })
                    .active(|style| match styles.active_background {
                        Some(background) => style.bg(background),
                        None => style,
                    })
                    .when_some(on_click, |button, handler| {
                        button.on_click(move |event, window, cx| handler(event, window, cx))
                    })
            })
            .children(
                focus_target
                    .zip(key_click)
                    .map(|(target, handler)| target.element(handler)),
            )
            .when(loading, |button| {
                button.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(crate::CircularProgress::new(
                            "icon-button-loading",
                            crate::CircularProgressProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: if matches!(props.variant, Variant::Solid | Variant::Soft)
                                {
                                    Variant::Plain
                                } else {
                                    Variant::Soft
                                },
                                color: ColorValue::Custom(spinner_color),
                                ..crate::CircularProgressProps::default()
                            },
                        )),
                )
            })
            .map(|button| {
                let content = match self.content {
                    IconButtonContent::Icon(icon) => icon.size(px(icon_size)).into_any_element(),
                    IconButtonContent::Element(element) => element,
                };
                if loading {
                    button.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(0.0)
                            .child(content),
                    )
                } else {
                    button.child(content)
                }
            })
    }
}
