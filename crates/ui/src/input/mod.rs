use gpui::{
    AnyElement, App, BoxShadow, CursorStyle, ElementId, Entity, Focusable, FontWeight, Window, div,
    point, prelude::*, px, relative,
};
use mutualzz_ui_core::{
    Color, ColorValue, Shape, ShapeValue, Size, SizeValue, TypographyColor, TypographyColorValue,
    TypographyLevel, Variant, resolve_shape_value, theme_spacing,
};

use crate::input_base::{InputState, InputType, resolve_input_base_size};
use crate::input_datetime::DateTimeInputState;
use crate::input_password::{password_icon_size, password_toggle, resolve_password_icon_color};
use crate::input_root::resolve_input_root_styles;
use crate::use_theme::ActiveTheme;

const ROOT_GAP: f32 = 1.0;
const FOCUS_RING_WIDTH: f32 = 2.0;
const BASE_MARGIN_TOP: f32 = 1.0;
const NATIVE_LINE_HEIGHT: f32 = 1.2;
const DECORATOR_SPACING_EM: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;
const SEARCH_CANCEL_SIZE_EM: f32 = 0.8;
const SEARCH_CANCEL_MARGIN_START: f32 = 1.0;
const SEARCH_CANCEL_MARGIN_END: f32 = 3.0;
const SEARCH_CANCEL_ALPHA: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub shape: ShapeValue,
    pub full_width: bool,
    pub error: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub icon_visible: bool,
}

impl Default for InputProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            text_color: TypographyColorValue::Theme(TypographyColor::Inherit),
            variant: Variant::Outlined,
            size: SizeValue::Size(Size::Md),
            shape: ShapeValue::Shape(Shape::Rounded),
            full_width: false,
            error: false,
            disabled: false,
            read_only: false,
            icon_visible: true,
        }
    }
}

enum InputContent {
    Text(Entity<InputState>),
    DateTime(Entity<DateTimeInputState>),
}

impl InputContent {
    fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
        match self {
            Self::Text(state) => state.focus_handle(cx),
            Self::DateTime(state) => state.focus_handle(cx),
        }
    }

    fn is_password(&self, cx: &App) -> bool {
        match self {
            Self::Text(state) => state.read(cx).input_type() == InputType::Password,
            Self::DateTime(_) => false,
        }
    }
}

#[derive(IntoElement)]
pub struct Input {
    id: ElementId,
    state: InputContent,
    props: InputProps,
    start_decorator: Option<AnyElement>,
    padding: Option<gpui::Pixels>,
    min_height: Option<gpui::Pixels>,
    align_start: bool,
    end_decorator: Option<AnyElement>,
    search: bool,
}

impl Input {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>, props: InputProps) -> Self {
        Self::with_content(id.into(), InputContent::Text(state.clone()), props)
    }

    pub fn date_time(
        id: impl Into<ElementId>,
        state: &Entity<DateTimeInputState>,
        props: InputProps,
    ) -> Self {
        Self::with_content(id.into(), InputContent::DateTime(state.clone()), props)
    }

    fn with_content(id: ElementId, state: InputContent, props: InputProps) -> Self {
        Self {
            id,
            state,
            props,
            start_decorator: None,
            padding: None,
            min_height: None,
            align_start: false,
            end_decorator: None,
            search: false,
        }
    }

    pub fn start_decorator(mut self, element: impl IntoElement) -> Self {
        self.start_decorator = Some(element.into_any_element());
        self
    }

    pub fn padding(mut self, padding: gpui::Pixels) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn min_height(mut self, min_height: gpui::Pixels) -> Self {
        self.min_height = Some(min_height);
        self
    }

    pub fn align_start(mut self) -> Self {
        self.align_start = true;
        self
    }

    pub fn end_decorator(mut self, element: impl IntoElement) -> Self {
        self.end_decorator = Some(element.into_any_element());
        self
    }

    pub fn search(mut self) -> Self {
        self.search = true;
        self
    }
}

pub fn search_cancel_visible(
    disabled: bool,
    read_only: bool,
    focused: bool,
    hovered: bool,
    empty: bool,
) -> bool {
    !disabled && !read_only && (focused || hovered) && !empty
}

fn decorator_wrapper(element: AnyElement, is_start: bool, spacing: f32) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .when(is_start, |wrapper| wrapper.ml(px(spacing)))
        .when(!is_start, |wrapper| wrapper.mr(px(spacing)))
        .on_mouse_down(gpui::MouseButton::Left, |_event, window, _cx| {
            window.prevent_default();
        })
        .child(element)
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let search_hover = self.search.then(|| {
            window.use_keyed_state(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "search-hover".into()),
                cx,
                |_window, _cx| false,
            )
        });
        let styles = resolve_input_root_styles(
            cx.theme(),
            props.color,
            props.text_color,
            props.variant,
            props.error,
            props.read_only,
        );
        let base_size = resolve_input_base_size(props.size, props.full_width);
        let high_contrast_outline = crate::accessibility::high_contrast_outline(cx.theme());
        let radius = px(resolve_shape_value(props.shape));
        let decorator_spacing = TypographyLevel::BodyMd.style().font_size * DECORATOR_SPACING_EM;
        let focus_handle = self.state.focus_handle(cx);
        let focused = focus_handle.contains_focused(window, cx);
        let is_password = self.state.is_password(cx);
        let is_text = matches!(
            self.state,
            InputContent::Text(_) | InputContent::DateTime(_)
        );
        let search_cancel = match (&self.state, &search_hover) {
            (InputContent::Text(text_state), Some(hover_state)) => {
                let hovered = *hover_state.read(cx);
                let empty = text_state.read(cx).text().is_empty();
                Some((text_state.clone(), hover_state.clone(), hovered, empty))
            }
            _ => None,
        };

        let focus_styles = styles.focus.filter(|_| focused);
        let background = focus_styles
            .map(|focus| focus.background)
            .or(styles.background);
        let border_color = focus_styles
            .and_then(|focus| focus.border_color)
            .or(styles.border_color);
        let ring_color = focus_styles.and_then(|focus| focus.ring_color);
        let hover_styles = styles.hover.filter(|_| !focused && !props.disabled);

        let end_decorator = self.end_decorator.or_else(|| match &self.state {
            InputContent::Text(text_state) => (is_password && props.icon_visible).then(|| {
                password_toggle(
                    text_state,
                    password_icon_size(props.size),
                    resolve_password_icon_color(cx.theme(), props.color, props.variant),
                    props.disabled,
                    cx,
                )
                .into_any_element()
            }),
            InputContent::DateTime(date_state) => Some(DateTimeInputState::picker_decorator(
                date_state,
                props.disabled,
                cx,
            )),
        });

        div()
            .id(self.id)
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .flex()
            .flex_row()
            .map(|root| {
                if self.align_start {
                    root.items_start()
                } else {
                    root.items_center()
                }
            })
            .gap(theme_spacing(ROOT_GAP))
            .when(props.full_width, |root| root.w_full())
            .when_some(self.min_height, |root, min_height| root.min_h(min_height))
            .min_w_0()
            .flex_shrink(1.0)
            .overflow_hidden()
            .when_some(self.padding, |root, padding| root.p(padding))
            .rounded(radius)
            .text_color(styles.text_color)
            .when_some(background, |root, background| root.bg(background))
            .when_some(border_color, |root, border_color| {
                root.border_1().border_color(border_color)
            })
            .map(|root| {
                let shadows: Vec<BoxShadow> = ring_color
                    .map(|ring_color| BoxShadow {
                        color: ring_color,
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(0.0),
                        spread_radius: px(FOCUS_RING_WIDTH),
                        inset: false,
                    })
                    .into_iter()
                    .chain(high_contrast_outline)
                    .collect();
                if shadows.is_empty() {
                    root
                } else {
                    root.shadow(shadows)
                }
            })
            .when_some(hover_styles, |root, hover| {
                root.hover(move |style| {
                    let style = style.bg(hover.background);
                    match hover.border_color {
                        Some(border_color) => style.border_color(border_color),
                        None => style,
                    }
                })
            })
            .when(props.disabled, |root| {
                root.opacity(DISABLED_OPACITY)
                    .cursor(CursorStyle::OperationNotAllowed)
            })
            .when(!props.disabled, |root| {
                root.when(is_text && self.min_height.is_some(), |root| {
                    root.cursor(CursorStyle::IBeam)
                })
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    move |_event, window, cx| {
                        if !window.default_prevented() {
                            window.focus(&focus_handle, cx);
                            window.prevent_default();
                        }
                    },
                )
            })
            .when_some(self.start_decorator, |root, decorator| {
                root.child(decorator_wrapper(decorator, true, decorator_spacing))
            })
            .child(
                div()
                    .id("input-base")
                    .flex()
                    .flex_grow(1.0)
                    .items_center()
                    .min_w_0()
                    .when_some(base_size.width, |base, width| base.w(px(width)))
                    .min_h(px(base_size.min_height))
                    .px(px(base_size.padding_inline))
                    .mt(px(BASE_MARGIN_TOP))
                    .rounded(radius)
                    .text_size(px(base_size.font_size))
                    .line_height(relative(NATIVE_LINE_HEIGHT))
                    .font_weight(FontWeight::NORMAL)
                    .when(!props.disabled && is_text, |base| {
                        base.cursor(CursorStyle::IBeam)
                    })
                    .child(match self.state {
                        InputContent::Text(state) => state.into_any_element(),
                        InputContent::DateTime(state) => state.into_any_element(),
                    })
                    .when_some(
                        search_cancel,
                        |base, (text_state, hover_state, hovered, empty)| {
                            let icon_color = gpui::Hsla {
                                a: SEARCH_CANCEL_ALPHA,
                                ..styles.text_color
                            };
                            let visible = search_cancel_visible(
                                props.disabled,
                                props.read_only,
                                focused,
                                hovered,
                                empty,
                            );
                            base.on_hover(move |hovered, _window, cx| {
                                let hovered = *hovered;
                                hover_state.update(cx, |state, cx| {
                                    if *state != hovered {
                                        *state = hovered;
                                        cx.notify();
                                    }
                                });
                            })
                            .child(
                                div()
                                    .id("input-search-cancel")
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .ml(px(SEARCH_CANCEL_MARGIN_START))
                                    .mr(px(SEARCH_CANCEL_MARGIN_END))
                                    .cursor(CursorStyle::Arrow)
                                    .when(!visible, |cancel| cancel.opacity(0.0))
                                    .when(visible, |cancel| {
                                        cancel.on_click(move |_event, window, cx| {
                                            cx.stop_propagation();
                                            text_state
                                                .update(cx, |input, cx| input.clear(window, cx));
                                        })
                                    })
                                    .child(
                                        gpui_phosphor::Icon::new(gpui_phosphor::IconName::X)
                                            .size(px(base_size.font_size * SEARCH_CANCEL_SIZE_EM))
                                            .color(icon_color),
                                    ),
                            )
                        },
                    ),
            )
            .when_some(end_decorator, |root, decorator| {
                root.child(decorator_wrapper(decorator, false, decorator_spacing))
            })
    }
}

#[cfg(test)]
mod search_tests {
    use super::search_cancel_visible;

    #[test]
    fn cancel_button_needs_text_and_focus_or_hover_on_an_editable_field() {
        assert!(search_cancel_visible(false, false, true, false, false));
        assert!(search_cancel_visible(false, false, false, true, false));
        assert!(!search_cancel_visible(false, false, false, false, false));
        assert!(!search_cancel_visible(false, false, true, true, true));
        assert!(!search_cancel_visible(true, false, true, true, false));
        assert!(!search_cancel_visible(false, true, true, true, false));
    }
}

#[cfg(test)]
mod layout_tests {
    use std::ops::Range;
    use std::rc::Rc;

    use gpui::{AnyElement, App, Context, Entity, TestAppContext, Window, div, px};

    use super::*;
    use crate::{InputAtoms, InputState};

    const CONTAINER_WIDTH: f32 = 600.0;

    struct NoAtoms;

    impl InputAtoms for NoAtoms {
        fn ranges(&self, _text: &str) -> Vec<Range<usize>> {
            Vec::new()
        }

        fn render(&self, _source: &str, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
            None
        }
    }

    struct Description {
        input: Entity<InputState>,
        align_start: bool,
    }

    impl Render for Description {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let input = Input::new(
                "description",
                &self.input,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            )
            .padding(px(8.0))
            .min_height(px(80.0));
            div().w(px(CONTAINER_WIDTH)).flex().flex_row().child(
                div()
                    .id("page")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(24.0))
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap(px(32.0)).child(
                        div().flex().flex_col().child(if self.align_start {
                            input.align_start()
                        } else {
                            input
                        }),
                    )),
            )
        }
    }

    fn text_width(cx: &mut TestAppContext, align_start: bool) -> f32 {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let input = cx.new(|cx| {
                InputState::new(cx)
                    .with_atoms(Rc::new(NoAtoms))
                    .with_multiline(1, None)
            });
            input.update(cx, |input, cx| input.set_content("hello world", window, cx));
            Description { input, align_start }
        });
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let input = view.read_with(cx, |view, _cx| view.input.clone());
        let bounds = input.read_with(cx, |input, _cx| input.bounds());
        f32::from(bounds.expect("input was painted").size.width)
    }

    #[gpui::test]
    fn multiline_text_fills_the_input(cx: &mut TestAppContext) {
        let width = text_width(cx, false);
        assert!(
            width > CONTAINER_WIDTH / 2.0 && width < CONTAINER_WIDTH,
            "text area is {width}px wide"
        );
    }

    #[gpui::test]
    fn top_aligned_multiline_text_fills_the_input(cx: &mut TestAppContext) {
        let width = text_width(cx, true);
        assert!(
            width > CONTAINER_WIDTH / 2.0 && width < CONTAINER_WIDTH,
            "text area is {width}px wide"
        );
    }
}
