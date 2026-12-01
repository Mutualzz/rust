use gpui::{App, FontWeight, HighlightStyle, StyledText, div, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_client::staff::{DATE_TIME_FORMAT, StaffAction, describe_action, format_staff_date};
use mutualzz_i18n::t_args;
use mutualzz_ui::{ActiveTheme, StyledTypography, Surface};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::staff_card;

fn action_text(action: &str) -> String {
    match describe_action(action) {
        Ok(description) => {
            let args: Vec<(&str, &dyn std::fmt::Display)> = description
                .args
                .iter()
                .map(|(name, value)| (*name, value as &dyn std::fmt::Display))
                .collect();
            t_args(description.key, &args)
        }
        Err(raw) => raw,
    }
}

pub fn staff_action_card(entry: &StaffAction, cx: &App) -> Surface {
    let muted = cx.theme().typography.colors.muted;
    let actor = entry.actor.display_name().to_owned();
    let actor_length = actor.len();
    let line = format!("{actor} {}", action_text(&entry.action));
    staff_card(IconName::ClockCounterClockwise, cx).child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.1))
            .min_w_0()
            .child(div().typography(TypographyLevel::BodySm).child(
                StyledText::new(line).with_highlights([(
                    0..actor_length,
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..HighlightStyle::default()
                    },
                )]),
            ))
            .when_some(entry.reason.clone(), |column, reason| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(reason),
                )
            })
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(format_staff_date(&entry.created_at, DATE_TIME_FORMAT)),
            ),
    )
}
