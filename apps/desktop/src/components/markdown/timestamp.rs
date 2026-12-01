use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Pixels, SharedString, Task, Window, div, prelude::*, px,
    relative,
};
use mutualzz_client::markdown::{ParsedTimestamp, TimestampStyle};
use mutualzz_client::timestamp_text::{relative_timestamp_interval, timestamp_label};
use mutualzz_ui::{ActiveTheme, Tooltip, TooltipFragment};
use mutualzz_ui_core::with_alpha;

const PILL_RADIUS: f32 = 4.0;
const PILL_PADDING_EM: f32 = 0.2;
const PILL_ALPHA: u8 = 20;
const PILL_LINE_HEIGHT: f32 = 1.2;

struct RelativeClock {
    _tick: Task<()>,
}

impl RelativeClock {
    fn new(seconds: i64, cx: &mut Context<Self>) -> Self {
        Self {
            _tick: cx.spawn(async move |clock, cx| {
                loop {
                    let interval = relative_timestamp_interval(seconds);
                    cx.background_executor()
                        .timer(Duration::from_millis(interval))
                        .await;
                    if clock.update(cx, |_clock, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        }
    }
}

fn timestamp_text(
    id: &SharedString,
    timestamp: ParsedTimestamp,
    window: &mut Window,
    cx: &mut App,
) -> String {
    let ParsedTimestamp { seconds, style } = timestamp;
    if style == TimestampStyle::Relative {
        window.use_keyed_state(
            SharedString::from(format!("{id}-clock-{seconds}")),
            cx,
            move |_window, cx| RelativeClock::new(seconds, cx),
        );
    }
    timestamp_label(timestamp)
}

fn full_timestamp(timestamp: ParsedTimestamp) -> String {
    timestamp_label(ParsedTimestamp {
        style: TimestampStyle::FullDateTime,
        ..timestamp
    })
}

fn pill_padding(window: &Window) -> Pixels {
    window.text_style().font_size.to_pixels(window.rem_size()) * PILL_PADDING_EM
}

fn pill_piece(cx: &App) -> Div {
    div()
        .bg(with_alpha(cx.theme().typography.colors.muted, PILL_ALPHA))
        .line_height(relative(PILL_LINE_HEIGHT))
        .whitespace_nowrap()
}

pub fn timestamp_pill(
    id: SharedString,
    timestamp: ParsedTimestamp,
    show_tooltip: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text = timestamp_text(&id, timestamp, window, cx);
    let pill = pill_piece(cx)
        .max_w_full()
        .px(pill_padding(window))
        .rounded(px(PILL_RADIUS))
        .text_ellipsis()
        .when(!show_tooltip, |pill| pill.user_select_none())
        .child(text);
    if !show_tooltip {
        return pill.into_any_element();
    }
    Tooltip::new(
        id,
        crate::components::tooltip::props(full_timestamp(timestamp)),
    )
    .child(pill)
    .into_any_element()
}

pub fn timestamp_words(
    id: SharedString,
    timestamp: ParsedTimestamp,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let text = timestamp_text(&id, timestamp, window, cx);
    let title = full_timestamp(timestamp);
    let padding = pill_padding(window);
    let words: Vec<&str> = text.split_inclusive(' ').collect();
    let count = words.len();
    words
        .into_iter()
        .enumerate()
        .map(|(index, word)| {
            let piece = pill_piece(cx)
                .when(index == 0, |piece| {
                    piece.pl(padding).rounded_l(px(PILL_RADIUS))
                })
                .when(index + 1 == count, |piece| {
                    piece.pr(padding).rounded_r(px(PILL_RADIUS))
                })
                .child(word.to_owned());
            Tooltip::new(id.clone(), crate::components::tooltip::props(title.clone()))
                .fragment(TooltipFragment { index, count })
                .child(piece)
                .into_any_element()
        })
        .collect()
}
