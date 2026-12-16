use gpui::{AnyElement, App, Hsla, Window, div, prelude::*, px};
use mutualzz_ui_core::{Color, Orientation, Variant, darken, with_alpha};

use crate::button::{Button, ButtonColor, ButtonJoin, resolve_button_color};
use crate::use_theme::ActiveTheme;

const DISABLED_OPACITY: f32 = 0.5;
const SOLID_SEPARATOR_DARKEN: f32 = 0.3;
const SOLID_SEPARATOR_ALPHA: u8 = 40;
const PLAIN_SEPARATOR_DARKEN: f32 = 0.3;
const SOFT_SEPARATOR_DARKEN: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonGroupProps {
    pub orientation: Orientation,
    pub spacing: f32,
    pub color: ButtonColor,
    pub variant: Variant,
    pub separator_color: Option<ButtonColor>,
    pub full_width: bool,
    pub disabled: bool,
}

impl Default for ButtonGroupProps {
    fn default() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            spacing: 0.0,
            color: ButtonColor::from(Color::Primary),
            variant: Variant::Solid,
            separator_color: None,
            full_width: false,
            disabled: false,
        }
    }
}

pub enum ButtonGroupItem {
    Button(Box<Button>),
    Element(AnyElement),
}

impl From<Button> for ButtonGroupItem {
    fn from(button: Button) -> Self {
        Self::Button(Box::new(button))
    }
}

impl From<ButtonGroup> for ButtonGroupItem {
    fn from(group: ButtonGroup) -> Self {
        Self::Element(group.into_any_element())
    }
}

#[derive(IntoElement)]
pub struct ButtonGroup {
    props: ButtonGroupProps,
    items: Vec<ButtonGroupItem>,
}

impl ButtonGroup {
    pub fn new(props: ButtonGroupProps) -> Self {
        Self {
            props,
            items: Vec::new(),
        }
    }

    pub fn item(mut self, item: impl Into<ButtonGroupItem>) -> Self {
        self.items.push(item.into());
        self
    }
}

fn separator(props: ButtonGroupProps, cx: &App) -> Option<Hsla> {
    let theme = cx.theme();
    if let Some(color) = props.separator_color {
        return (props.variant != Variant::Outlined).then(|| resolve_button_color(color, theme));
    }
    let resolved = resolve_button_color(props.color, theme);
    match props.variant {
        Variant::Solid => Some(with_alpha(
            darken(resolved, SOLID_SEPARATOR_DARKEN),
            SOLID_SEPARATOR_ALPHA,
        )),
        Variant::Outlined => None,
        Variant::Plain => Some(darken(resolved, PLAIN_SEPARATOR_DARKEN)),
        Variant::Soft => Some(darken(resolved, SOFT_SEPARATOR_DARKEN)),
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let joined = props.spacing <= 0.0;
        let separator_color = separator(props, cx);
        let button_count = self
            .items
            .iter()
            .filter(|item| matches!(item, ButtonGroupItem::Button(_)))
            .count();
        let mut button_index = 0;
        let children: Vec<AnyElement> = self
            .items
            .into_iter()
            .map(|item| match item {
                ButtonGroupItem::Button(button) if joined => {
                    let join = ButtonJoin {
                        orientation: props.orientation,
                        first: button_index == 0,
                        last: button_index + 1 == button_count,
                        separator: separator_color,
                    };
                    button_index += 1;
                    (*button)
                        .join(join)
                        .disabled_by_group(props.disabled)
                        .into_any_element()
                }
                ButtonGroupItem::Button(button) => (*button)
                    .disabled_by_group(props.disabled)
                    .into_any_element(),
                ButtonGroupItem::Element(element) => element,
            })
            .collect();
        div()
            .flex()
            .flex_wrap()
            .items_stretch()
            .map(|group| match props.orientation {
                Orientation::Horizontal => group.flex_row(),
                Orientation::Vertical => group.flex_col(),
            })
            .when(!joined, |group| group.gap(px(props.spacing)))
            .when(props.full_width, |group| group.flex_grow(1.0).w_full())
            .when(props.disabled, |group| group.opacity(DISABLED_OPACITY))
            .children(children)
    }
}
