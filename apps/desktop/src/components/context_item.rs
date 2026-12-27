use std::rc::Rc;

use gpui::{App, ElementId, Entity, SharedString, Window, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, HorizontalAlign, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, ShapeValue, Size, SizeValue, TypographyLevel, Variant, resolve_color,
};

use crate::components::context_menu::ContextMenu;

const ITEM_RADIUS: f32 = 6.0;
const ICON_SIZE: f32 = 12.0;
const CHECKBOX_SIZE: f32 = 14.0;

pub type ContextItemAction = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub struct ContextItem {
    pub label: SharedString,
    pub color: Option<Color>,
    pub start_icon: Option<(IconName, Weight)>,
    pub end_icon: Option<(IconName, Weight)>,
    pub end_check: bool,
    pub end_checkbox: Option<bool>,
    pub end_text: Option<SharedString>,
    pub disabled: bool,
    pub keep_open: bool,
    pub action: ContextItemAction,
}

impl ContextItem {
    pub fn new(
        label: impl Into<SharedString>,
        action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            color: None,
            start_icon: None,
            end_icon: None,
            end_check: false,
            end_checkbox: None,
            end_text: None,
            disabled: false,
            keep_open: false,
            action: Rc::new(action),
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn end_checkbox(mut self, checked: bool) -> Self {
        self.end_checkbox = Some(checked);
        self
    }

    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn end_text(mut self, text: impl Into<SharedString>) -> Self {
        self.end_text = Some(text.into());
        self
    }

    pub fn start_icon(mut self, name: IconName, weight: Weight) -> Self {
        self.start_icon = Some((name, weight));
        self
    }

    pub fn end_icon(mut self, name: IconName, weight: Weight) -> Self {
        self.end_icon = Some((name, weight));
        self
    }

    pub fn end_check(mut self, checked: bool) -> Self {
        self.end_check = checked;
        self
    }
}

pub fn context_item(
    item: ContextItem,
    id: impl Into<ElementId>,
    menu: Entity<ContextMenu>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let text_color = match item.color {
        Some(_) => None,
        None => Some(ColorValue::Custom(theme.typography.colors.primary)),
    };
    let button_color = item.color.unwrap_or(Color::Primary);
    let icon_color = text_color
        .map(|color| resolve_color(color, theme))
        .unwrap_or_else(|| resolve_color(ColorValue::Theme(button_color), theme));
    let action = item.action;
    let keep_open = item.keep_open;
    let muted = theme.typography.colors.muted;

    Button::new(
        id,
        item.label,
        ButtonProps {
            variant: Variant::Plain,
            color: ButtonColor::from(button_color),
            text_color,
            size: SizeValue::Size(Size::Sm),
            shape: ShapeValue::Radius(ITEM_RADIUS),
            horizontal_align: HorizontalAlign::Left,
            full_width: true,
            disabled: item.disabled,
            ..ButtonProps::default()
        },
    )
    .when_some(item.start_icon, |button, (name, weight)| {
        button.start_decorator(Icon::new(name).weight(weight))
    })
    .when(item.end_check, |button| {
        button.end_decorator(
            Icon::new(IconName::Check)
                .weight(Weight::Bold)
                .size(gpui::px(ICON_SIZE))
                .color(cx.theme().colors.success),
        )
    })
    .when_some(item.end_icon, |button, (name, weight)| {
        button.end_decorator(
            Icon::new(name)
                .weight(weight)
                .size(gpui::px(ICON_SIZE))
                .color(icon_color),
        )
    })
    .when_some(item.end_text, |button, text| {
        button.end_decorator(
            gpui::div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(text),
        )
    })
    .when_some(item.end_checkbox, |button, checked| {
        button.end_decorator(mutualzz_ui::Checkbox::new(
            "context-item-checkbox",
            mutualzz_ui::CheckboxProps {
                size: SizeValue::Pixels(CHECKBOX_SIZE),
                checked,
                ..mutualzz_ui::CheckboxProps::default()
            },
        ))
    })
    .on_click(move |_event, window, cx| {
        action(window, cx);
        menu.update(cx, |menu, cx| {
            if keep_open {
                cx.notify();
            } else {
                menu.hide(window, cx);
            }
        });
    })
}
