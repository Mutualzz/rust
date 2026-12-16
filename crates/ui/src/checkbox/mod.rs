use gpui::{App, ElementId, Hsla, SharedString, Window, div, prelude::*, px, svg};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, Theme, Variant, is_light, negate, resolve_color,
    resolve_size, with_alpha,
};

use crate::assets::{CHECKBOX_CHECK_ICON, CHECKBOX_INDETERMINATE_ICON};
use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 12.0;
const MEDIUM_SIZE: f32 = 16.0;
const LARGE_SIZE: f32 = 20.0;
const ICON_RATIO: f32 = 0.5;
const LABEL_GAP_RATIO: f32 = 0.5;
const BOX_RADIUS: f32 = 4.0;
const DISABLED_OPACITY: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckboxProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub checked: bool,
    pub indeterminate: bool,
    pub disabled: bool,
}

impl Default for CheckboxProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Md),
            checked: false,
            indeterminate: false,
            disabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckboxStyles {
    pub background: Option<Hsla>,
    pub foreground: Hsla,
    pub border: Option<Hsla>,
    pub hover_background: Hsla,
    pub active_background: Hsla,
}

pub fn resolve_checkbox_styles(
    theme: &Theme,
    color: ColorValue,
    variant: Variant,
    checked: bool,
) -> CheckboxStyles {
    let base = resolve_color(color, theme);
    let alpha = |percent| with_alpha(base, percent);
    let primary_text = theme.typography.colors.primary;
    let on = if is_light(base) {
        negate(primary_text)
    } else {
        primary_text
    };
    match variant {
        Variant::Solid => CheckboxStyles {
            background: Some(base),
            foreground: on,
            border: Some(base),
            hover_background: alpha(if checked { 80 } else { 10 }),
            active_background: alpha(if checked { 70 } else { 20 }),
        },
        Variant::Outlined => CheckboxStyles {
            background: checked.then(|| alpha(10)),
            foreground: base,
            border: Some(base),
            hover_background: alpha(20),
            active_background: alpha(30),
        },
        Variant::Soft => CheckboxStyles {
            background: Some(alpha(if checked { 30 } else { 10 })),
            foreground: base,
            border: None,
            hover_background: alpha(if checked { 40 } else { 20 }),
            active_background: alpha(if checked { 50 } else { 30 }),
        },
        Variant::Plain => CheckboxStyles {
            background: None,
            foreground: base,
            border: None,
            hover_background: alpha(if checked { 20 } else { 10 }),
            active_background: alpha(if checked { 30 } else { 20 }),
        },
    }
}

const FOCUS_RING_WIDTH: f32 = 3.0;

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    props: CheckboxProps,
    label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, props: CheckboxProps) -> Self {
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

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let size = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let styles = resolve_checkbox_styles(cx.theme(), props.color, props.variant, props.checked);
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
        let ring_color = resolve_checkbox_styles(cx.theme(), props.color, props.variant, true)
            .background
            .unwrap_or(styles.foreground);
        let focus_ring = focus_target
            .as_ref()
            .and_then(|target| target.ring(ring_color, FOCUS_RING_WIDTH));
        let box_group = SharedString::from(format!("checkbox-{:?}", self.id));
        let hover_background = styles.hover_background;
        let active_background = styles.active_background;
        let indicator = div()
            .id(ElementId::from((self.id.clone(), "indicator")))
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded(px(BOX_RADIUS))
            .when_some(styles.background, |indicator, background| {
                indicator.bg(background)
            })
            .when_some(styles.border, |indicator, border| {
                indicator.border_1().border_color(border)
            })
            .when_some(focus_ring, |indicator, ring| indicator.shadow(vec![ring]))
            .group_hover(box_group.clone(), move |style| style.bg(hover_background))
            .group_active(box_group.clone(), move |style| style.bg(active_background))
            .when(checked || props.indeterminate, |indicator| {
                indicator.child(
                    svg()
                        .path(if props.indeterminate {
                            CHECKBOX_INDETERMINATE_ICON
                        } else {
                            CHECKBOX_CHECK_ICON
                        })
                        .size(px(size * ICON_RATIO))
                        .text_color(styles.foreground),
                )
            });
        div()
            .id(self.id)
            .user_select_none()
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .group(box_group)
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
            .child(indicator)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_ui_web() {
        assert_eq!(
            resolve_size(
                SizeValue::Size(Size::Sm),
                SMALL_SIZE,
                MEDIUM_SIZE,
                LARGE_SIZE
            ),
            12.0
        );
    }
}
