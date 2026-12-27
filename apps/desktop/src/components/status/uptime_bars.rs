use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_client::status::{
    DailyUptime, format_status_day, format_uptime, uptime_slots, uptime_tone,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, StyledTypography, Tooltip, TooltipPlacement, TooltipProps};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use super::tone_color;

const BAR_ROW_HEIGHT: f32 = 28.0;
const BAR_MIN_WIDTH: f32 = 2.0;
const BAR_RADIUS: f32 = 2.0;
const EMPTY_ALPHA: u8 = 25;

fn slot_tooltip(slot: &DailyUptime, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let muted_line = |text: String| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(text)
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(format_status_day(&slot.day)),
        )
        .child(muted_line(match slot.uptime {
            Some(uptime) => t_args(
                "common:statusPage.uptime",
                &[("uptime", &format_uptime(uptime))],
            ),
            None => t("common:statusPage.noData"),
        }))
        .children(slot.latency_ms.map(|latency| {
            muted_line(t_args(
                "common:statusPage.latency",
                &[("latency", &latency.to_string())],
            ))
        }))
        .into_any_element()
}

pub fn uptime_bars(id_prefix: &str, daily: &[DailyUptime], days: u32, cx: &App) -> AnyElement {
    let now_ms = chrono::Utc::now().timestamp_millis();
    let empty_color = with_alpha(cx.theme().colors.neutral, EMPTY_ALPHA);
    let muted = cx.theme().typography.colors.muted;
    let bars = uptime_slots(daily, days, now_ms).into_iter().map(|slot| {
        let color = uptime_tone(slot.uptime).map_or(empty_color, |tone| tone_color(tone, cx));
        Tooltip::new(
            SharedString::from(format!("{id_prefix}-uptime-{}", slot.day)),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..crate::components::tooltip::props("")
            },
        )
        .grow()
        .content(slot_tooltip(&slot, cx))
        .child(
            div()
                .flex_1()
                .min_w(px(BAR_MIN_WIDTH))
                .rounded(px(BAR_RADIUS))
                .bg(color),
        )
    });
    let caption = |text: String| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(text)
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(theme_spacing(0.25))
                .h(px(BAR_ROW_HEIGHT))
                .children(bars),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .child(caption(t_args(
                    "common:statusPage.daysAgo",
                    &[("days", &days.to_string())],
                )))
                .child(caption(t("common:statusPage.today"))),
        )
        .into_any_element()
}
