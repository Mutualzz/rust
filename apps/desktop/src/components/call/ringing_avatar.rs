use std::time::{Duration, Instant};

use gpui::{App, Div, SharedString, Window, div, ease_out_quint, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::ActiveTheme;

use crate::components::user::user_avatar::user_avatar_without_menu;

const RING_COUNT: usize = 3;
const RING_PERIOD: Duration = Duration::from_millis(1800);
const RING_DELAY: Duration = Duration::from_millis(600);
const RING_BORDER: f32 = 3.0;
const RING_START_OPACITY: f32 = 0.65;
const COMPACT_MAX_SIZE: f32 = 90.0;
const COMPACT_PAD_RATIO: f32 = 0.35;
const PAD_RATIO: f32 = 0.5;
const COMPACT_RING_SCALE: f32 = 1.45;
const RING_SCALE: f32 = 1.75;
const DIM_OPACITY: f32 = 0.55;
const DIM_BRIGHTNESS: f32 = 0.72;

pub struct RingingAvatarProps<'a> {
    pub id: SharedString,
    pub user: Option<&'a User>,
    pub size: f32,
    pub pulsing: bool,
    pub dimmed: Option<bool>,
}

struct RingClock(Instant);

fn ring_progress(elapsed: Duration, index: usize) -> Option<f32> {
    let delay = RING_DELAY * index as u32;
    let since = elapsed.checked_sub(delay)?;
    let period = RING_PERIOD.as_secs_f32();
    Some((since.as_secs_f32() % period) / period)
}

pub fn ringing_avatar(
    props: RingingAvatarProps<'_>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let size = props.size;
    let compact = size <= COMPACT_MAX_SIZE;
    let ring_pad = (size
        * if compact {
            COMPACT_PAD_RATIO
        } else {
            PAD_RATIO
        })
    .ceil();
    let ring_scale = if compact {
        COMPACT_RING_SCALE
    } else {
        RING_SCALE
    };
    let should_dim = props.dimmed.unwrap_or(props.pulsing);
    let ring_color = cx.theme().colors.success;
    let outer = size + ring_pad * 2.0;

    let rings: Vec<Div> = if props.pulsing {
        let clock = window.use_keyed_state(props.id, cx, |_window, _cx| RingClock(Instant::now()));
        let elapsed = clock.read(cx).0.elapsed();
        window.request_animation_frame();
        (0..RING_COUNT)
            .filter_map(|index| ring_progress(elapsed, index))
            .map(|progress| {
                let eased = ease_out_quint()(progress);
                let scale = 1.0 + (ring_scale - 1.0) * eased;
                let diameter = size * scale;
                div()
                    .absolute()
                    .left(px((outer - diameter) / 2.0))
                    .top(px((outer - diameter) / 2.0))
                    .size(px(diameter))
                    .rounded_full()
                    .border(px(RING_BORDER * scale))
                    .border_color(ring_color)
                    .opacity(RING_START_OPACITY * (1.0 - eased))
            })
            .collect()
    } else {
        Vec::new()
    };

    let avatar = div()
        .relative()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .flex_none()
        .child(user_avatar_without_menu(props.user, rest, size, false, cx))
        .when(should_dim, |avatar| {
            avatar.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(1.0 - DIM_BRIGHTNESS)),
            )
        });

    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(outer))
        .children(rings)
        .child(
            div()
                .relative()
                .flex_none()
                .size(px(size))
                .when(should_dim, |wrapper| wrapper.opacity(DIM_OPACITY))
                .when(props.pulsing, |wrapper| {
                    wrapper.child(
                        div()
                            .absolute()
                            .left(px(-RING_BORDER))
                            .top(px(-RING_BORDER))
                            .size(px(size + RING_BORDER * 2.0))
                            .rounded_full()
                            .border(px(RING_BORDER))
                            .border_color(ring_color),
                    )
                })
                .child(avatar),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_start_staggered_and_repeat_every_period() {
        assert_eq!(ring_progress(Duration::ZERO, 0), Some(0.0));
        assert_eq!(ring_progress(Duration::from_millis(300), 1), None);
        assert_eq!(ring_progress(Duration::from_millis(600), 1), Some(0.0));
        let wrapped = ring_progress(Duration::from_millis(2700), 0).expect("progress");
        assert!((wrapped - 0.5).abs() < 0.001, "{wrapped}");
    }
}
