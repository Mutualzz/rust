use gpui::{AnyElement, App, Hsla, Window, div, prelude::*, px};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{Breakpoint, breakpoint_for_width};

pub const TICKET_LIST_WIDTH: f32 = 320.0;
const DIVIDER_ALPHA: f32 = 0.12;

pub fn ticket_divider_color(cx: &App) -> Hsla {
    cx.theme().typography.colors.primary.opacity(DIVIDER_ALPHA)
}

fn window_breakpoint(window: &Window) -> Breakpoint {
    breakpoint_for_width(f32::from(window.viewport_size().width))
}

pub fn is_ticket_view_narrow(window: &Window) -> bool {
    window_breakpoint(window) < Breakpoint::Md
}

pub fn is_ticket_view_compact(window: &Window) -> bool {
    window_breakpoint(window) < Breakpoint::Lg
}

pub fn ticket_split_view(
    list: AnyElement,
    detail: AnyElement,
    show_detail: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let narrow = is_ticket_view_narrow(window);
    let list = (!narrow || !show_detail).then(|| {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .min_h_0()
            .map(|column| {
                if narrow {
                    column.w_full()
                } else {
                    column
                        .w(px(TICKET_LIST_WIDTH))
                        .border_r_1()
                        .border_color(ticket_divider_color(cx))
                }
            })
            .child(list)
    });
    let detail = (!narrow || show_detail).then(|| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .min_w_0()
            .min_h_0()
            .child(detail)
    });
    div()
        .flex()
        .flex_row()
        .flex_1()
        .w_full()
        .min_w_0()
        .min_h_0()
        .children(list)
        .children(detail)
        .into_any_element()
}
