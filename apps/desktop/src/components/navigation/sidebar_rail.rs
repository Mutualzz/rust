use std::rc::Rc;

use gpui::{App, Div, SharedString, Window, div, prelude::*, px, relative};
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
                    "sidebar-rail-logo-pill",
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
                .child(crate::components::tour::product_tour::tour_target(
                    "direct-messages",
                )),
        )
        .into_any_element()
}
