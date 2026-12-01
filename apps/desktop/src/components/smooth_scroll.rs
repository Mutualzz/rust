use std::time::{Duration, Instant};

use gpui::{AsyncApp, Bounds, Context, Pixels, ScrollHandle, Task, WeakEntity, point};

const SMOOTH_SCROLL_DURATION: Duration = Duration::from_millis(300);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

pub fn ease_in_out(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress < 0.5 {
        4.0 * progress * progress * progress
    } else {
        1.0 - (-2.0 * progress + 2.0).powi(3) / 2.0
    }
}

pub fn offset_to_show_at_top(handle: &ScrollHandle, target: Bounds<Pixels>) -> Pixels {
    let offset = handle.offset();
    let container = handle.bounds();
    let wanted = offset.y - (target.top() - container.top());
    wanted.clamp(-handle.max_offset().y, Pixels::ZERO)
}

pub fn smooth_scroll_into_view<View: 'static>(
    handle: ScrollHandle,
    target: impl Fn(&ScrollHandle) -> Option<Bounds<Pixels>> + 'static,
    cx: &mut Context<View>,
) -> Task<()> {
    cx.spawn(async move |view, cx| {
        cx.background_executor().timer(FRAME_INTERVAL).await;
        let Some(target_bounds) = target(&handle) else {
            return;
        };
        let target_y = offset_to_show_at_top(&handle, target_bounds);
        animate_offset(handle, target_y, view, cx).await;
    })
}

pub fn smooth_scroll_to<View: 'static>(
    handle: ScrollHandle,
    target_y: Pixels,
    cx: &mut Context<View>,
) -> Task<()> {
    cx.spawn(async move |view, cx| animate_offset(handle, target_y, view, cx).await)
}

async fn animate_offset<View: 'static>(
    handle: ScrollHandle,
    target_y: Pixels,
    view: WeakEntity<View>,
    cx: &mut AsyncApp,
) {
    let start = handle.offset();
    let started = Instant::now();
    loop {
        let progress = started.elapsed().as_secs_f32() / SMOOTH_SCROLL_DURATION.as_secs_f32();
        let eased = ease_in_out(progress);
        let y = start.y + (target_y - start.y) * eased;
        let updated = view.update(cx, |_view, cx| {
            handle.set_offset(point(start.x, y));
            cx.notify();
        });
        if updated.is_err() || progress >= 1.0 {
            return;
        }
        cx.background_executor().timer(FRAME_INTERVAL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_slow_and_lands_exactly() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert!(ease_in_out(0.1) < 0.1);
        assert!(ease_in_out(0.9) > 0.9);
        assert_eq!(ease_in_out(2.0), 1.0);
    }
}
