use gpui::{App, CursorStyle, ElementId, Entity, Focusable, Window, div, prelude::*, px, relative};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyColor, TypographyColorValue, Variant,
    contrast_color, resolve_color, resolve_size, resolve_typography_color, with_alpha,
};

use crate::input_base::InputState;
use crate::use_theme::ActiveTheme;

const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;
const MIN_HEIGHT_RATIO: f32 = 4.0;
const PADDING_BLOCK_RATIO: f32 = 0.5;
const PADDING_INLINE_RATIO: f32 = 0.75;
const GAP_EM: f32 = 0.375;
const RADIUS: f32 = 8.0;
const LINE_HEIGHT: f32 = 1.5;
const DISABLED_OPACITY: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextareaProps {
    pub color: ColorValue,
    pub text_color: TypographyColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub disabled: bool,
}

impl Default for TextareaProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            text_color: TypographyColorValue::Theme(TypographyColor::Inherit),
            variant: Variant::Outlined,
            size: SizeValue::Size(Size::Md),
            disabled: false,
        }
    }
}

#[derive(IntoElement)]
pub struct Textarea {
    id: ElementId,
    state: Entity<InputState>,
    props: TextareaProps,
}

impl Textarea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>, props: TextareaProps) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            props,
        }
    }
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let theme = cx.theme();
        let base = resolve_color(props.color, theme);
        let text_color = resolve_typography_color(props.text_color, theme);
        let font_size = resolve_size(
            props.size,
            SMALL_FONT_SIZE,
            MEDIUM_FONT_SIZE,
            LARGE_FONT_SIZE,
        );
        let focus_handle = self.state.focus_handle(cx);
        let focused = focus_handle.contains_focused(window, cx);
        let background = theme.colors.background.solid();
        let (fill, border, color) = match props.variant {
            Variant::Solid => (
                Some(if focused { with_alpha(base, 90) } else { base }),
                None,
                Some(contrast_color(theme, base)),
            ),
            Variant::Outlined => (
                Some(if focused {
                    with_alpha(base, 5)
                } else {
                    background
                }),
                Some(if focused { base } else { with_alpha(base, 30) }),
                text_color,
            ),
            Variant::Soft => (
                Some(with_alpha(base, if focused { 15 } else { 10 })),
                None,
                text_color,
            ),
            Variant::Plain => (focused.then(|| with_alpha(base, 5)), None, text_color),
        };
        div()
            .id(self.id)
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .flex()
            .items_start()
            .gap(px(font_size * GAP_EM))
            .rounded(px(RADIUS))
            .min_w_0()
            .w_full()
            .min_h(px(font_size * MIN_HEIGHT_RATIO))
            .text_size(px(font_size))
            .line_height(relative(LINE_HEIGHT))
            .when_some(fill, |root, fill| root.bg(fill))
            .when_some(border, |root, border| root.border_1().border_color(border))
            .when_some(color, |root, color| root.text_color(color))
            .when(props.disabled, |root| {
                root.opacity(DISABLED_OPACITY)
                    .cursor(CursorStyle::OperationNotAllowed)
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .py(px(font_size * PADDING_BLOCK_RATIO))
                    .px(px(font_size * PADDING_INLINE_RATIO))
                    .when(!props.disabled, |input| {
                        input
                            .cursor(CursorStyle::IBeam)
                            .on_mouse_down(gpui::MouseButton::Left, move |_event, window, cx| {
                                window.focus(&focus_handle, cx)
                            })
                    })
                    .child(self.state),
            )
    }
}
