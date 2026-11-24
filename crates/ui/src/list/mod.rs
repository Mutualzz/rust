use gpui::{
    AnyElement, App, ClickEvent, ElementId, Hsla, SharedString, Window, div, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, Orientation, Size, SizeValue, Theme, Variant, resolve_color, resolve_size,
    with_alpha,
};

use crate::button::{ButtonColor, resolve_button_container_styles};
use crate::use_theme::ActiveTheme;

const SMALL_FONT_SIZE: f32 = 12.0;
const MEDIUM_FONT_SIZE: f32 = 14.0;
const LARGE_FONT_SIZE: f32 = 16.0;
const GAP_RATIO: f32 = 0.3;
const MIN_HEIGHT_RATIO: f32 = 2.5;
const MARKER_PADDING_EM: f32 = 0.5;
const OUTLINED_ALPHA: u8 = 30;
const SOFT_ALPHA: u8 = 10;
const BUTTON_PADDING_BLOCK: f32 = 1.0;
const BUTTON_PADDING_INLINE: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarker {
    Disc,
    Circle,
    Square,
    Decimal,
}

impl ListMarker {
    pub fn text(self, index: usize) -> String {
        match self {
            Self::Disc => "\u{2022} ".to_string(),
            Self::Circle => "\u{25e6} ".to_string(),
            Self::Square => "\u{25aa} ".to_string(),
            Self::Decimal => format!("{}. ", index + 1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub orientation: Orientation,
    pub marker: Option<ListMarker>,
}

impl Default for ListProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            variant: Variant::Plain,
            size: SizeValue::Size(Size::Md),
            orientation: Orientation::Vertical,
            marker: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListSurface {
    pub background: Option<Hsla>,
    pub border_color: Option<Hsla>,
}

pub fn resolve_list_surface(theme: &Theme, color: ColorValue, variant: Variant) -> ListSurface {
    let base = resolve_color(color, theme);
    match variant {
        Variant::Solid => ListSurface {
            background: Some(base),
            border_color: None,
        },
        Variant::Outlined => ListSurface {
            background: None,
            border_color: Some(with_alpha(base, OUTLINED_ALPHA)),
        },
        Variant::Soft => ListSurface {
            background: Some(with_alpha(base, SOFT_ALPHA)),
            border_color: None,
        },
        Variant::Plain => ListSurface {
            background: None,
            border_color: None,
        },
    }
}

pub struct ListItem {
    label: SharedString,
    start_decorator: Option<AnyElement>,
    end_decorator: Option<AnyElement>,
}

impl ListItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            start_decorator: None,
            end_decorator: None,
        }
    }

    pub fn start_decorator(mut self, element: impl IntoElement) -> Self {
        self.start_decorator = Some(element.into_any_element());
        self
    }

    pub fn end_decorator(mut self, element: impl IntoElement) -> Self {
        self.end_decorator = Some(element.into_any_element());
        self
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct ListItemButton {
    id: ElementId,
    label: SharedString,
    color: Option<ColorValue>,
    variant: Option<Variant>,
    start_decorator: Option<AnyElement>,
    on_click: Option<ClickHandler>,
}

impl ListItemButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: None,
            variant: None,
            start_decorator: None,
            on_click: None,
        }
    }

    pub fn color(mut self, color: ColorValue) -> Self {
        self.color = Some(color);
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }

    pub fn start_decorator(mut self, element: impl IntoElement) -> Self {
        self.start_decorator = Some(element.into_any_element());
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

enum ListChild {
    Item(ListItem),
    Button(ListItemButton),
}

#[derive(IntoElement)]
pub struct List {
    props: ListProps,
    children: Vec<ListChild>,
}

impl List {
    pub fn new(props: ListProps) -> Self {
        Self {
            props,
            children: Vec::new(),
        }
    }

    pub fn item(mut self, item: ListItem) -> Self {
        self.children.push(ListChild::Item(item));
        self
    }

    pub fn button(mut self, button: ListItemButton) -> Self {
        self.children.push(ListChild::Button(button));
        self
    }
}

fn render_item(item: ListItem, index: usize, props: ListProps, cx: &App) -> AnyElement {
    let font_size = resolve_size(
        props.size,
        SMALL_FONT_SIZE,
        MEDIUM_FONT_SIZE,
        LARGE_FONT_SIZE,
    );
    let surface = resolve_list_surface(cx.theme(), props.color, props.variant);
    let marker = props.marker;
    div()
        .relative()
        .flex()
        .flex_row()
        .text_size(px(font_size))
        .min_h(px(font_size * MIN_HEIGHT_RATIO))
        .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
        .when_some(surface.background, |row, background| row.bg(background))
        .when_some(surface.border_color, |row, border_color| {
            row.border_1().border_color(border_color)
        })
        .map(|row| match marker {
            Some(marker) => row
                .items_baseline()
                .py(px(font_size * MARKER_PADDING_EM))
                .child(marker.text(index)),
            None => row.items_center().gap(px(font_size * GAP_RATIO)),
        })
        .children(item.start_decorator)
        .child(item.label)
        .children(item.end_decorator)
        .into_any_element()
}

fn render_button(button: ListItemButton, props: ListProps, cx: &App) -> AnyElement {
    let font_size = resolve_size(
        props.size,
        SMALL_FONT_SIZE,
        MEDIUM_FONT_SIZE,
        LARGE_FONT_SIZE,
    );
    let variant = button.variant.unwrap_or(props.variant);
    let color = button.color.unwrap_or(props.color);
    let button_color = match color {
        ColorValue::Theme(color) => ButtonColor::from(color),
        other => ButtonColor::Custom(resolve_color(other, cx.theme())),
    };
    let styles =
        resolve_button_container_styles(cx.theme(), button_color, None, variant, false, false);
    let border_color = styles.border_color.filter(|_| variant != Variant::Outlined);
    let hover_background = styles.hover_background;
    let active_background = styles.active_background;
    div()
        .id(button.id)
        .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .justify_start()
        .w_full()
        .cursor_pointer()
        .gap(px(font_size * GAP_RATIO))
        .text_size(px(font_size))
        .min_h(px(font_size * MIN_HEIGHT_RATIO))
        .py(px(BUTTON_PADDING_BLOCK))
        .px(px(BUTTON_PADDING_INLINE))
        .text_color(styles.text_color)
        .when_some(styles.background, |row, background| row.bg(background))
        .when_some(border_color, |row, border_color| {
            row.border_1().border_color(border_color)
        })
        .hover(move |style| match hover_background {
            Some(background) => style.bg(background),
            None => style,
        })
        .active(move |style| match active_background {
            Some(background) => style.bg(background),
            None => style,
        })
        .on_mouse_down(gpui::MouseButton::Left, |_event, window, _cx| {
            window.prevent_text_selection()
        })
        .when_some(button.start_decorator, |row, decorator| {
            row.child(div().flex().flex_none().items_center().child(decorator))
        })
        .child(div().flex().flex_none().items_center().child(button.label))
        .when_some(button.on_click, |row, handler| row.on_click(handler))
        .into_any_element()
}

impl RenderOnce for List {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let surface = resolve_list_surface(cx.theme(), props.color, props.variant);
        let horizontal = props.orientation == Orientation::Horizontal;
        let children: Vec<AnyElement> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(index, child)| match child {
                ListChild::Item(item) => render_item(item, index, props, cx),
                ListChild::Button(button) => render_button(button, props, cx),
            })
            .collect();
        div()
            .relative()
            .flex()
            .w_full()
            .flex_grow(1.0)
            .self_start()
            .map(|list| {
                if horizontal {
                    list.flex_row()
                        .when(props.marker.is_some(), |list| list.flex_wrap())
                } else {
                    list.flex_col()
                }
            })
            .when_some(surface.background, |list, background| list.bg(background))
            .when_some(surface.border_color, |list, border_color| {
                list.border_1().border_color(border_color)
            })
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_match_chromium_inside_markers() {
        assert_eq!(ListMarker::Disc.text(0), "\u{2022} ");
        assert_eq!(ListMarker::Decimal.text(2), "3. ");
    }
}
