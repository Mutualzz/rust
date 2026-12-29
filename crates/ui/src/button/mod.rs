mod helpers;
mod types;

pub(crate) use helpers::resolve_button_color;
pub use helpers::{ButtonContainerStyles, resolve_button_container_styles};
pub use types::ButtonColor;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Hsla, MouseButton, Pixels, SharedString,
    Window, div, prelude::*, px, relative,
};
use gpui_phosphor::Icon;
use mutualzz_ui_core::{
    Color, ColorValue, Orientation, Shape, ShapeValue, Size, SizeValue, Variant,
    resolve_shape_value, resolve_size,
};

use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;
const PADDING_RATIO: f32 = 0.6;
const GAP_RATIO: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HorizontalAlign {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonProps {
    pub variant: Variant,
    pub color: ButtonColor,
    pub text_color: Option<ColorValue>,
    pub size: SizeValue,
    pub shape: ShapeValue,
    pub padding: Option<Pixels>,
    pub horizontal_align: HorizontalAlign,
    pub full_width: bool,
    pub expand: bool,
    pub disabled: bool,
    pub selected: bool,
    pub loading: bool,
}

impl Default for ButtonProps {
    fn default() -> Self {
        Self {
            variant: Variant::Solid,
            color: ButtonColor::from(Color::Primary),
            text_color: None,
            size: SizeValue::Size(Size::Md),
            shape: ShapeValue::Shape(Shape::Rounded),
            padding: None,
            horizontal_align: HorizontalAlign::Center,
            full_width: false,
            expand: false,
            disabled: false,
            selected: false,
            loading: false,
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonJoin {
    pub orientation: Orientation,
    pub first: bool,
    pub last: bool,
    pub separator: Option<Hsla>,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    props: ButtonProps,
    start_decorator: Option<Icon>,
    start_decorator_turns: f32,
    start_element: Option<AnyElement>,
    end_decorator: Option<AnyElement>,
    content: Option<AnyElement>,
    join: Option<ButtonJoin>,
    on_click: Option<ClickHandler>,
    padding_x: Option<Pixels>,
    aria_label: Option<SharedString>,
}

impl Button {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        props: ButtonProps,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            props,
            start_decorator: None,
            start_decorator_turns: 0.0,
            start_element: None,
            end_decorator: None,
            content: None,
            join: None,
            on_click: None,
            padding_x: None,
            aria_label: None,
        }
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn padding_x(mut self, padding: Pixels) -> Self {
        self.padding_x = Some(padding);
        self
    }

    pub(crate) fn join(mut self, join: ButtonJoin) -> Self {
        self.join = Some(join);
        self
    }

    pub(crate) fn disabled_by_group(mut self, group_disabled: bool) -> Self {
        self.props.disabled |= group_disabled;
        self
    }

    pub fn start_decorator(mut self, icon: Icon) -> Self {
        self.start_decorator = Some(icon);
        self
    }

    pub fn start_element(mut self, element: impl IntoElement) -> Self {
        self.start_element = Some(element.into_any_element());
        self
    }

    pub fn start_decorator_rotated(mut self, icon: Icon, turns: f32) -> Self {
        self.start_decorator = Some(icon);
        self.start_decorator_turns = turns;
        self
    }

    pub fn content(mut self, element: impl IntoElement) -> Self {
        self.content = Some(element.into_any_element());
        self
    }

    pub fn end_decorator(mut self, element: impl IntoElement) -> Self {
        self.end_decorator = Some(element.into_any_element());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let on_click: Option<crate::focus_target::ClickHandler> = self
            .on_click
            .filter(|_handler| !props.disabled && !props.loading)
            .map(Rc::from);
        let focus_target = on_click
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
        let styles = resolve_button_container_styles(
            cx.theme(),
            props.color,
            props.text_color,
            props.variant,
            props.disabled || props.loading,
            props.selected,
        );
        let font_size = resolve_size(
            props.size,
            SMALL_FONT_SIZE,
            MEDIUM_FONT_SIZE,
            LARGE_FONT_SIZE,
        );
        let padding = props.padding.unwrap_or(px(font_size * PADDING_RATIO));
        let disabled = props.disabled || props.loading;
        let loading = props.loading;
        let spinner_color = resolve_button_color(props.color, cx.theme());
        let content_justify = props.horizontal_align;

        let button = div()
            .id(self.id)
            .when_some(self.aria_label, |button, label| {
                button.role(gpui::accesskit::Role::Button).aria_label(label)
            })
            .on_mouse_down(MouseButton::Left, |_event, window, _cx| {
                window.prevent_text_selection()
            })
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .whitespace_nowrap()
            .gap(px(font_size * GAP_RATIO))
            .p(padding)
            .when_some(self.padding_x, |button, padding_x| button.px(padding_x))
            .rounded(px(resolve_shape_value(props.shape)))
            .when_some(self.join, |button, join| {
                let zero = px(0.0);
                match join.orientation {
                    Orientation::Horizontal => button
                        .when(join.first, |button| {
                            button.rounded_tr(zero).rounded_br(zero)
                        })
                        .when(join.last, |button| button.rounded_tl(zero).rounded_bl(zero))
                        .when_some(join.separator.filter(|_| !join.first), |button, color| {
                            button.border_l_1().border_color(color)
                        }),
                    Orientation::Vertical => button
                        .when(join.first, |button| {
                            button.rounded_bl(zero).rounded_br(zero)
                        })
                        .when(join.last, |button| button.rounded_tl(zero).rounded_tr(zero))
                        .when_some(join.separator.filter(|_| !join.first), |button, color| {
                            button.border_t_1().border_color(color)
                        }),
                }
            })
            .when_some(
                self.join.filter(|join| !join.first && !join.last),
                |button, _join| button.rounded(px(0.0)),
            )
            .when(!outlines.is_empty(), |button| button.shadow(outlines))
            .text_size(px(font_size))
            .line_height(relative(1.0))
            .text_color(styles.text_color)
            .cursor(if disabled {
                CursorStyle::OperationNotAllowed
            } else {
                CursorStyle::PointingHand
            })
            .when(props.full_width, |button| button.w_full())
            .map(|button| {
                if props.expand {
                    button
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(relative(0.0))
                } else {
                    button.flex_none()
                }
            })
            .map(|button| match (props.full_width, props.horizontal_align) {
                (_, HorizontalAlign::Left) => button.justify_start(),
                (_, HorizontalAlign::Right) => button.justify_end(),
                (true, HorizontalAlign::Center) => button.justify_center(),
                (false, HorizontalAlign::Center) => button.justify_between(),
            })
            .when_some(styles.background, |button, background| {
                button.bg(background)
            })
            .when_some(styles.border_color, |button, border_color| {
                button.border_1().border_color(border_color)
            });

        let button = if disabled {
            button
                .opacity(DISABLED_OPACITY)
                .when_some(styles.disabled_background, |button, background| {
                    button.bg(background)
                })
                .when_some(styles.disabled_border_color, |button, border_color| {
                    button.border_color(border_color)
                })
        } else {
            button
                .hover(move |style| {
                    let style = match styles.hover_background {
                        Some(background) => style.bg(background),
                        None => style,
                    };
                    match styles.hover_border_color {
                        Some(border_color) => style.border_color(border_color),
                        None => style,
                    }
                })
                .active(move |style| match styles.active_background {
                    Some(background) => style.bg(background),
                    None => style,
                })
                .when_some(on_click.clone(), |button, handler| {
                    button.on_click(move |event, window, cx| handler(event, window, cx))
                })
        };

        button
            .children(
                focus_target
                    .zip(on_click)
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
                            "button-loading",
                            crate::CircularProgressProps {
                                size: SizeValue::Pixels(font_size),
                                variant: if matches!(props.variant, Variant::Solid | Variant::Soft)
                                {
                                    Variant::Plain
                                } else {
                                    Variant::Soft
                                },
                                color: mutualzz_ui_core::ColorValue::Custom(spinner_color),
                                ..crate::CircularProgressProps::default()
                            },
                        )),
                )
            })
            .when_some(self.start_decorator, |button, icon| {
                let turns = self.start_decorator_turns;
                let decorator = match icon.path() {
                    Ok(path) if turns != 0.0 => gpui::svg()
                        .flex_none()
                        .size(px(font_size))
                        .text_color(styles.text_color)
                        .path(path)
                        .with_transformation(gpui::Transformation::rotate(gpui::percentage(turns)))
                        .into_any_element(),
                    _ => icon.size(px(font_size)).into_any_element(),
                };
                button.child(div().flex().flex_none().items_center().child(decorator))
            })
            .when_some(self.start_element, |button, element| {
                button.child(div().flex().flex_none().items_center().child(element))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .when(loading, |content| content.opacity(0.0))
                    .map(|content| match content_justify {
                        HorizontalAlign::Left => content.justify_start(),
                        HorizontalAlign::Center => content.justify_center(),
                        HorizontalAlign::Right => content.justify_end(),
                    })
                    .map(|content| match self.content {
                        Some(element) => content.child(element),
                        None => content.child(self.label),
                    }),
            )
            .when_some(self.end_decorator, |button, element| {
                button.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_end()
                        .child(element),
                )
            })
    }
}
