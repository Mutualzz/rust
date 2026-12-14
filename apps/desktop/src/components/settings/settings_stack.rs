use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::settings::settings_sidebar::DIVIDER_ALPHA;
use crate::components::settings::types::SettingsSubcategory;

const SECTION_GAP: f32 = 3.0;
const SECTION_DIVIDER_SPACE: f32 = 6.0;

pub fn settings_stack_section(
    index: usize,
    subcategory: SettingsSubcategory,
    content: AnyElement,
    cx: &App,
) -> AnyElement {
    let colors = cx.theme().typography.colors;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .gap(theme_spacing(SECTION_GAP))
        .when(index > 0, |section| {
            section
                .mt(theme_spacing(SECTION_DIVIDER_SPACE))
                .pt(theme_spacing(SECTION_DIVIDER_SPACE))
                .border_t_1()
                .border_color(colors.primary.opacity(DIVIDER_ALPHA))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .font_weight(FontWeight::BOLD)
                        .child(t(subcategory.title_key)),
                )
                .children(subcategory.description_key.map(|description_key| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(colors.muted)
                        .child(t(description_key))
                })),
        )
        .child(content)
        .into_any_element()
}
