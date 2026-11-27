use mutualzz_i18n::t;
use std::time::Duration;

use gpui::{AnyElement, App, Context, FontWeight, Task, Window, div, prelude::*, relative};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::presence::{
    PresenceActivity, activity_progress, activity_type_label, format_track_clock,
    non_custom_activities, parse_activities,
};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, with_alpha};

use super::{BlockContext, BlockFrame, block_surface, element_key};
use crate::components::presence::activity_icon::activity_icon_rounded;
use mutualzz_ui::StyledNumerals;

const TICK_INTERVAL: Duration = Duration::from_secs(1);
const PAPER_ELEVATION: i8 = 2;
const ARTWORK_SIZE: f32 = 72.0;
const ARTWORK_RADIUS: f32 = 8.0;
const IDLE_ICON_SIZE: f32 = 20.0;
const IDLE_ICON_OPACITY: f32 = 0.5;
const TYPE_OPACITY: f32 = 0.65;
const TITLE_WEIGHT: FontWeight = FontWeight::EXTRA_BOLD;
const ARTIST_OPACITY: f32 = 0.75;
const LYRIC_ICON_SIZE: f32 = 12.0;
const BAR_HEIGHT: f32 = 4.0;
const BAR_RADIUS: f32 = 2.0;
const BAR_TRACK_ALPHA: u8 = 15;
const TIME_OPACITY: f32 = 0.6;

struct NowPlayingTicker {
    _task: Task<()>,
}

impl NowPlayingTicker {
    fn new(cx: &mut Context<Self>) -> Self {
        let task = cx.spawn(async move |ticker, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                if ticker.update(cx, |_ticker, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self { _task: task }
    }
}

pub fn listening_activity(context: &BlockContext, cx: &App) -> Option<PresenceActivity> {
    let presence = context
        .client_state
        .read(cx)
        .presences
        .get(context.owner_id)?;
    if presence.status == "offline" {
        return None;
    }
    let activities = parse_activities(&presence.activities);
    non_custom_activities(&activities)
        .into_iter()
        .find(|activity| activity.activity_type == "listening")
        .cloned()
}

fn single_line(element: gpui::Div) -> gpui::Div {
    element
        .min_w_0()
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
}

pub fn now_playing_block(
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    window.use_keyed_state(
        element_key(context, "now-playing-ticker"),
        cx,
        |_window, cx| NowPlayingTicker::new(cx),
    );
    let scale = frame.scale;
    let theme = cx.theme().clone();
    let accent = theme.colors.success;
    let content = match listening_activity(context, cx) {
        None => div()
            .flex()
            .flex_row()
            .items_center()
            .gap(scale.spacing(1.0))
            .child(
                div().opacity(IDLE_ICON_OPACITY).child(
                    Icon::new(IconName::MusicNotes)
                        .weight(Weight::Fill)
                        .size(scale.px(IDLE_ICON_SIZE)),
                ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_size(scale.font_sm())
                    .text_color(theme.typography.colors.muted)
                    .child(t("settings:profile.nowPlaying.idle")),
            )
            .into_any_element(),
        Some(listening) => {
            let now_ms = chrono::Utc::now().timestamp_millis();
            let progress = activity_progress(&listening, now_ms);
            let name = listening.name.clone().unwrap_or_default();
            let type_line = match activity_type_label(&listening.activity_type) {
                Some(label) => format!("{label} \u{b7} {name}"),
                None => name.clone(),
            };
            let title = listening
                .details
                .as_deref()
                .map(str::trim)
                .filter(|details| !details.is_empty())
                .map(str::to_owned)
                .unwrap_or(name);
            let artist = listening
                .state
                .as_deref()
                .map(str::trim)
                .filter(|state| !state.is_empty())
                .map(str::to_owned);
            let lyric_line = crate::stores::lyrics_store::current_line(&listening, cx);
            let time_text = |text: String| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_size(scale.font_xs())
                    .opacity(TIME_OPACITY)
                    .tabular_numbers()
                    .child(text)
            };
            div()
                .flex()
                .flex_col()
                .gap(scale.spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(scale.spacing(1.25))
                        .min_w_0()
                        .child(activity_icon_rounded(
                            &listening,
                            ARTWORK_SIZE * scale.0,
                            accent,
                            ARTWORK_RADIUS * scale.0,
                            context.rest,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(scale.spacing(0.25))
                                .min_w_0()
                                .flex_1()
                                .child(single_line(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_size(scale.font_xs())
                                        .font_weight(FontWeight::BOLD)
                                        .opacity(TYPE_OPACITY)
                                        .letter_spacing(gpui::LetterSpacing::Em(0.04))
                                        .child(type_line.to_uppercase()),
                                ))
                                .child(single_line(
                                    div()
                                        .text_size(scale.font_title())
                                        .font_weight(TITLE_WEIGHT)
                                        .child(title),
                                ))
                                .children(artist.map(|artist| {
                                    single_line(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .text_size(scale.font_sm())
                                            .opacity(ARTIST_OPACITY)
                                            .child(artist),
                                    )
                                }))
                                .children(lyric_line.map(|line| {
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(scale.spacing(0.5))
                                        .min_w_0()
                                        .child(
                                            div().flex_none().child(
                                                Icon::new(IconName::MusicNotes)
                                                    .weight(Weight::Fill)
                                                    .size(scale.px(LYRIC_ICON_SIZE))
                                                    .color(accent),
                                            ),
                                        )
                                        .child(single_line(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_size(scale.font_xs())
                                                .italic()
                                                .child(line),
                                        ))
                                })),
                        ),
                )
                .children(progress.map(|progress| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(scale.spacing(0.35))
                        .child(
                            div()
                                .h(scale.px(BAR_HEIGHT))
                                .rounded(scale.px(BAR_RADIUS))
                                .overflow_hidden()
                                .bg(with_alpha(theme.typography.colors.primary, BAR_TRACK_ALPHA))
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(progress.fraction))
                                        .rounded(scale.px(BAR_RADIUS))
                                        .bg(accent),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .child(time_text(format_track_clock(progress.elapsed_ms)))
                                .child(time_text(format_track_clock(progress.duration_ms))),
                        )
                }))
                .into_any_element()
        }
    };
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .justify_center()
                .size_full()
                .p(scale.spacing(1.5))
                .child(content),
        )
        .into_any_element()
}
