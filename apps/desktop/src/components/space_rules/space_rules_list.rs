use gpui::{AnyElement, App, FontWeight, div, prelude::*, px};
use mutualzz_ui::{PaperProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const RULE_RADIUS: f32 = 8.0;
const RULE_ELEVATION: i8 = 2;

pub fn space_rules_list(rules: &[String], cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .children(rules.iter().enumerate().map(|(index, rule)| {
            paper(
                PaperProps {
                    elevation: RULE_ELEVATION,
                    ..paper::default_props()
                },
                cx,
            )
            .flex_row()
            .items_start()
            .gap(theme_spacing(1.5))
            .px(theme_spacing(2.0))
            .py(theme_spacing(1.5))
            .rounded(px(RULE_RADIUS))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .flex_none()
                    .child(format!("{}.", index + 1)),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .flex_1()
                    .min_w_0()
                    .child(rule.clone()),
            )
        }))
        .into_any_element()
}
