use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Surface};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

pub const CARD_RADIUS: f32 = 12.0;
pub const CARD_INNER_RADIUS: f32 = CARD_RADIUS - 1.0;

pub fn settings_card(cx: &App) -> Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded(px(CARD_RADIUS))
    .py(theme_spacing(3.0))
    .px(theme_spacing(4.0))
    .gap(theme_spacing(2.0))
}

pub fn flush_settings_card(cx: &App) -> Surface {
    settings_card(cx).p_0().gap(px(0.0)).overflow_hidden()
}

pub fn card_heading(
    title: Option<SharedString>,
    description: Option<SharedString>,
    cx: &App,
) -> Option<AnyElement> {
    if title.is_none() && description.is_none() {
        return None;
    }
    let muted = cx.theme().typography.colors.muted;
    Some(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .children(title.map(|title| {
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .child(title)
            }))
            .children(description.map(|description| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(description)
            }))
            .into_any_element(),
    )
}
