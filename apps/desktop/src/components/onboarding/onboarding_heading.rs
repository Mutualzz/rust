use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::logo::logo;

const LOGO_SIZE: f32 = 48.0;

pub fn onboarding_heading(title: String, description: Option<String>, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .w_full()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(logo(cx).size(px(LOGO_SIZE)))
        .child(
            div()
                .typography(TypographyLevel::H4)
                .text_center()
                .child(title),
        )
        .children(description.map(|description| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .text_center()
                .child(description)
        }))
        .into_any_element()
}
