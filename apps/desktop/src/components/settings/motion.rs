use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Bounds, ElementId, Pixels, Window, div, prelude::*, px};

const UNFOLD_DURATION: Duration = Duration::from_millis(180);
const OPEN_SCALE: f32 = 0.95;
const OPEN_STIFFNESS: f32 = 550.0;
const OPEN_DAMPING: f32 = 30.0;
const OPEN_REST_DELTA: f32 = 0.005;

struct Unfold {
    open: bool,
    from: f32,
    started: Option<Instant>,
    height: Rc<Cell<Pixels>>,
}

impl Unfold {
    fn target(&self) -> f32 {
        if self.open { 1.0 } else { 0.0 }
    }

    fn progress(&self, now: Instant) -> f32 {
        let Some(started) = self.started else {
            return self.target();
        };
        let elapsed = now.duration_since(started).as_secs_f32() / UNFOLD_DURATION.as_secs_f32();
        if elapsed >= 1.0 {
            return self.target();
        }
        self.from + (self.target() - self.from) * gpui::css_ease(elapsed)
    }

    fn set_open(&mut self, open: bool, animated: bool, now: Instant) {
        if self.open == open {
            return;
        }
        self.from = self.progress(now);
        self.open = open;
        self.started = animated.then_some(now);
    }

    fn is_moving(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|started| now.duration_since(started) < UNFOLD_DURATION)
    }
}

pub fn unfold(
    id: impl Into<ElementId>,
    open: bool,
    content: impl FnOnce(&mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let state = window.use_keyed_state(id, cx, |_window, _cx| Unfold {
        open,
        from: 0.0,
        started: None,
        height: Rc::new(Cell::new(px(0.0))),
    });
    let now = Instant::now();
    let (progress, moving, height) = state.update(cx, |state, _cx| {
        state.set_open(open, !mutualzz_ui::reduced_motion(), now);
        (
            state.progress(now),
            state.is_moving(now),
            state.height.clone(),
        )
    });
    if !open && !moving {
        return None;
    }
    if moving {
        window.request_animation_frame();
    }
    let content = content(window, cx);
    let shown_height = height.get() * progress;
    Some(
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .when(moving, |wrapper| wrapper.h(shown_height).overflow_hidden())
            .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, _window, _cx| {
                if let Some(content) = children.first() {
                    height.set(content.size.height);
                }
            })
            .child(div().flex().flex_col().flex_none().w_full().child(content))
            .into_any_element(),
    )
}

fn spring_scale(elapsed: f32) -> Option<f32> {
    let frequency = OPEN_STIFFNESS.sqrt();
    let damping_ratio = OPEN_DAMPING / (2.0 * frequency);
    let damped_frequency = frequency * (1.0 - damping_ratio * damping_ratio).sqrt();
    let delta = 1.0 - OPEN_SCALE;
    let sine = damping_ratio * frequency * delta / damped_frequency;
    let envelope = (-damping_ratio * frequency * elapsed).exp();
    let angle = damped_frequency * elapsed;
    let scale = 1.0 - envelope * (sine * angle.sin() + delta * angle.cos());
    ((1.0 - scale).abs() > OPEN_REST_DELTA).then_some(scale)
}

struct OpenScale {
    started: Instant,
    done: bool,
}

pub fn open_scale(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Option<f32> {
    let state = window.use_keyed_state(id, cx, |_window, _cx| OpenScale {
        started: Instant::now(),
        done: mutualzz_ui::reduced_motion(),
    });
    let current = state.read(cx);
    if current.done {
        return None;
    }
    let scale = spring_scale(current.started.elapsed().as_secs_f32());
    if scale.is_none() {
        state.update(cx, |state, _cx| state.done = true);
    } else {
        window.request_animation_frame();
    }
    scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_springs_from_the_start_scale_to_rest() {
        assert_eq!(spring_scale(0.0), Some(OPEN_SCALE));
        let early = spring_scale(0.03).expect("still moving");
        assert!(early > OPEN_SCALE && early < 1.0);
        assert_eq!(spring_scale(0.5), None);
    }

    #[test]
    fn unfolding_turns_around_from_where_it_is() {
        let start = Instant::now();
        let mut unfold = Unfold {
            open: false,
            from: 0.0,
            started: None,
            height: Rc::default(),
        };
        unfold.set_open(true, true, start);
        assert_eq!(unfold.progress(start), 0.0);
        let half = start + UNFOLD_DURATION / 2;
        let reached = unfold.progress(half);
        assert!(reached > 0.0 && reached < 1.0);
        unfold.set_open(false, true, half);
        assert_eq!(unfold.progress(half), reached);
        assert_eq!(unfold.progress(half + UNFOLD_DURATION), 0.0);
        assert!(!unfold.is_moving(half + UNFOLD_DURATION));
        unfold.set_open(true, false, half + UNFOLD_DURATION);
        assert_eq!(unfold.progress(half + UNFOLD_DURATION), 1.0);
    }
}
