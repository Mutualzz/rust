use std::rc::Rc;

use gpui::{AnyElement, App, Div, SharedString, Window, div, prelude::*, px, relative};
use mutualzz_ui::{
    DividerColor, DividerProps, PaperProps, PaperVariant, Surface, Tooltip, TooltipPlacement,
    TooltipProps, divider, paper,
};
use mutualzz_ui_core::{TypographyColor, theme_spacing};

use crate::components::logo::logo;
use crate::components::sidebar_pill::{PillType, sidebar_pill};

pub const SIDEBAR_RAIL_WIDTH: f32 = 80.0;
pub const SIDEBAR_RAIL_ITEM_SIZE: f32 = 40.0;

const LOGO_HOVER_SCALE: f32 = 1.1;
const DIVIDER_WIDTH_FRACTION: f32 = 0.75;
const DIVIDER_OPACITY: f32 = 0.25;

pub type RailClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn sidebar_rail_paper(cx: &App) -> Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Plain,
            elevation: crate::components::paper::embossed(1, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .w(px(SIDEBAR_RAIL_WIDTH))
    .h_full()
    .items_center()
    .pt(theme_spacing(1.0))
    .pb(theme_spacing(1.0))
    .gap(theme_spacing(2.0))
    .overflow_hidden()
}

pub fn sidebar_rail_slot(group: impl Into<SharedString>) -> Div {
    div()
        .group(group)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(SIDEBAR_RAIL_ITEM_SIZE))
}

pub fn sidebar_rail_divider(cx: &App) -> Div {
    divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .w(relative(DIVIDER_WIDTH_FRACTION))
    .self_center()
    .flex_none()
    .opacity(DIVIDER_OPACITY)
}

pub fn sidebar_rail_tooltip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> Tooltip {
    let id = id.into();
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            placement: TooltipPlacement::Right,
            ..crate::components::tooltip::props(label)
        },
    )
}

pub fn sidebar_rail_logo(
    tooltip: &str,
    active: bool,
    unread: bool,
    badge: Option<AnyElement>,
    on_click: RailClickHandler,
    cx: &App,
) -> gpui::AnyElement {
    let group = SharedString::from("sidebar-rail-logo");
    let base_pill = if active {
        PillType::Active
    } else if unread {
        PillType::Unread
    } else {
        PillType::None
    };
    let hover_group = (base_pill == PillType::None).then(|| group.clone());
    let hover_size = SIDEBAR_RAIL_ITEM_SIZE * LOGO_HOVER_SCALE;

    sidebar_rail_tooltip("sidebar-rail-logo", tooltip)
        .child(
            sidebar_rail_slot(group)
                .child(sidebar_pill(
                    base_pill,
                    SIDEBAR_RAIL_ITEM_SIZE,
                    hover_group,
                    cx,
                ))
                .child(
                    div()
                        .id("sidebar-rail-logo-image")
                        .flex_none()
                        .size(px(SIDEBAR_RAIL_ITEM_SIZE))
                        .cursor_pointer()
                        .hover(move |style| style.size(px(hover_size)))
                        .child(logo(cx).size_full())
                        .on_click(move |_event, window, cx| on_click(window, cx)),
                )
                .children(badge),
        )
        .into_any_element()
}

pub const SIDEBAR_RAIL_ICON_SIZE: f32 = 20.0;
const ICON_ITEM_RADIUS: f32 = 15.0;

pub fn sidebar_rail_scroll(id: impl Into<SharedString>) -> gpui::Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_col()
        .items_center()
        .w_full()
        .min_h_0()
        .gap(theme_spacing(2.0))
        .overflow_y_scroll()
}

pub struct RailIconItem {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: gpui_phosphor::IconName,
    pub active: bool,
    pub unread: bool,
    pub on_click: RailClickHandler,
}

pub fn sidebar_rail_icon_item(item: RailIconItem, cx: &App) -> AnyElement {
    let RailIconItem {
        id,
        label,
        icon,
        active,
        unread,
        on_click,
    } = item;
    let group = SharedString::from(format!("{id}-slot"));
    let base_pill = if active {
        PillType::Active
    } else if unread {
        PillType::Unread
    } else {
        PillType::None
    };
    let hover_group = (base_pill == PillType::None).then(|| group.clone());
    let icon_color = mutualzz_ui::ActiveTheme::theme(cx)
        .typography
        .colors
        .primary;
    let aria_label = SharedString::from(label.to_string());
    sidebar_rail_tooltip(id.clone(), label)
        .child(
            sidebar_rail_slot(group)
                .child(sidebar_pill(
                    base_pill,
                    SIDEBAR_RAIL_ITEM_SIZE,
                    hover_group,
                    cx,
                ))
                .child(
                    mutualzz_ui::IconButton::new(
                        SharedString::from(format!("{id}-button")),
                        gpui_phosphor::Icon::new(icon)
                            .weight(gpui_phosphor::Weight::Fill)
                            .color(icon_color),
                        mutualzz_ui::IconButtonProps {
                            variant: if active {
                                mutualzz_ui_core::Variant::Soft
                            } else {
                                mutualzz_ui_core::Variant::Plain
                            },
                            color: if active {
                                mutualzz_ui_core::Color::Primary.into()
                            } else {
                                crate::components::icon_button::default_props(cx).color
                            },
                            size: mutualzz_ui_core::SizeValue::Pixels(SIDEBAR_RAIL_ICON_SIZE),
                            padding: px((SIDEBAR_RAIL_ITEM_SIZE - SIDEBAR_RAIL_ICON_SIZE) / 2.0),
                            shape: mutualzz_ui_core::ShapeValue::Radius(ICON_ITEM_RADIUS),
                            ..crate::components::icon_button::default_props(cx)
                        },
                    )
                    .aria_label(aria_label)
                    .on_click(move |_event, window, cx| on_click(window, cx)),
                ),
        )
        .into_any_element()
}
