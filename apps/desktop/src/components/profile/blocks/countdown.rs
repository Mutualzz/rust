use mutualzz_i18n::{t, t_args};
use std::time::Duration;

use gpui::{AnyElement, App, Context, FontWeight, SharedString, Task, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::profile::countdown::{
    CountdownState, countdown_state, format_countdown_target,
};
use mutualzz_ui::ActiveTheme;

use super::{BlockContext, BlockFrame, block_surface, element_key};
use mutualzz_ui::StyledNumerals;

const REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const PAPER_ELEVATION: i8 = 2;
const TITLE_ICON_SIZE: f32 = 16.0;
const VALUE_LINE_HEIGHT: f32 = 1.1;
const VALUE_WEIGHT: FontWeight = FontWeight::EXTRA_BOLD;

struct CountdownTicker {
    _task: Task<()>,
}

impl CountdownTicker {
    fn new(cx: &mut Context<Self>) -> Self {
        let task = cx.spawn(async move |ticker, cx| {
            loop {
                cx.background_executor().timer(REFRESH_INTERVAL).await;
                if ticker.update(cx, |_ticker, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self { _task: task }
    }
}

fn unit(value: i64, label: String, frame: &BlockFrame, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .items_center()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .font_weight(VALUE_WEIGHT)
                .text_size(frame.scale.font_title())
                .line_height(gpui::relative(VALUE_LINE_HEIGHT))
                .tabular_numbers()
                .child(value.to_string()),
        )
        .child(
            div()
                .text_size(frame.scale.font_xs())
                .text_color(muted)
                .child(label),
        )
        .into_any_element()
}

pub fn countdown_block(
    target_at: &str,
    title: Option<&str>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    window.use_keyed_state(
        element_key(context, "countdown-ticker"),
        cx,
        |_window, cx| CountdownTicker::new(cx),
    );
    let scale = frame.scale;
    let muted = cx.theme().typography.colors.muted;
    let now_ms = chrono::Utc::now().timestamp_millis();
    let state = countdown_state(target_at, now_ms);
    let content = match &state {
        CountdownState::Invalid => div()
            .text_size(scale.font_sm())
            .text_color(muted)
            .child(t("settings:profile.countdown.pickDate"))
            .into_any_element(),
        CountdownState::Remaining {
            days,
            hours,
            minutes,
        } => div()
            .flex()
            .flex_row()
            .w_full()
            .gap(scale.spacing(1.0))
            .child(unit(*days, t("settings:profile.countdown.days"), frame, cx))
            .child(unit(
                *hours,
                t("settings:profile.countdown.hours"),
                frame,
                cx,
            ))
            .child(unit(
                *minutes,
                t("settings:profile.countdown.minutes"),
                frame,
                cx,
            ))
            .into_any_element(),
        CountdownState::Today => div()
            .font_weight(VALUE_WEIGHT)
            .text_size(scale.font_title())
            .text_center()
            .child(t("settings:profile.countdown.today"))
            .into_any_element(),
        CountdownState::Happened(relative) => div()
            .font_weight(VALUE_WEIGHT)
            .text_size(scale.font_title())
            .text_center()
            .child(SharedString::from(t_args(
                "settings:profile.countdown.happened",
                &[("relative", &relative)],
            )))
            .into_any_element(),
    };
    let title: SharedString = title
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(&t("settings:profile.blocks.countdown"))
        .to_owned()
        .into();
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .flex_col()
        .items_center()
        .justify_center()
        .gap(scale.spacing(1.0))
        .p(scale.spacing(1.5))
        .child(
            div()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .gap(scale.spacing(0.75))
                .min_w_0()
                .child(
                    Icon::new(IconName::Timer)
                        .weight(Weight::Fill)
                        .size(scale.px(TITLE_ICON_SIZE)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_size(scale.font_sm())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(title),
                ),
        )
        .child(
            div()
                .relative()
                .flex()
                .w_full()
                .justify_center()
                .child(content),
        )
        .children(format_countdown_target(target_at).map(|formatted| {
            div()
                .relative()
                .text_size(scale.font_xs())
                .text_color(muted)
                .child(formatted)
        }))
        .into_any_element()
}
