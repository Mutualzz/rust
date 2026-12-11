use gpui::{AnyElement, App, SharedString, div, prelude::*, px, svg};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::assets::LIFEBUOY_DUOTONE_ICON;

const ICON_SIZE: f32 = 44.0;
const GAP: f32 = 3.5;
const PADDING: f32 = 6.0;

pub fn ticket_placeholder(
    label: impl Into<SharedString>,
    action: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(theme_spacing(GAP))
        .p(theme_spacing(PADDING))
        .child(
            svg()
                .flex_none()
                .size(px(ICON_SIZE))
                .text_color(muted)
                .path(LIFEBUOY_DUOTONE_ICON),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(muted)
                .text_center()
                .child(label.into()),
        )
        .children(action)
        .into_any_element()
}
