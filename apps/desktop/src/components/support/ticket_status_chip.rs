use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{ColorValue, TypographyLevel, resolve_color, theme_spacing};

use super::support_status_color;

const GAP: f32 = 1.5;
const PADDING_Y: f32 = 0.5;
const PADDING_LEFT: f32 = 1.75;
const PADDING_RIGHT: f32 = 2.25;
const DOT_SIZE: f32 = 7.0;
const BACKGROUND_ALPHA: f32 = 0.16;

pub fn ticket_status_chip(status: &str, label: impl Into<SharedString>, cx: &App) -> AnyElement {
    let color = resolve_color(ColorValue::Theme(support_status_color(status)), cx.theme());
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(theme_spacing(GAP))
        .py(theme_spacing(PADDING_Y))
        .pl(theme_spacing(PADDING_LEFT))
        .pr(theme_spacing(PADDING_RIGHT))
        .rounded_full()
        .bg(color.opacity(BACKGROUND_ALPHA))
        .child(
            div()
                .flex_none()
                .size(px(DOT_SIZE))
                .rounded_full()
                .bg(color),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(label.into()),
        )
        .into_any_element()
}
