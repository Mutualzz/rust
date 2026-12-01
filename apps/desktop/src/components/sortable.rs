use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    SharedString, Window, canvas, prelude::*, px,
};

const SLIDE_DURATION: Duration = Duration::from_millis(250);
#[derive(Clone, Copy)]
struct Slide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    started: Instant,
}

impl Slide {
    fn resting(value: Point<Pixels>, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            started: now,
        }
    }

    fn value(&self, now: Instant) -> Point<Pixels> {
        let progress = gpui::css_ease(
            now.saturating_duration_since(self.started).as_secs_f32()
                / SLIDE_DURATION.as_secs_f32(),
        );
        self.from + (self.to - self.from) * progress
    }

    fn is_moving(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.started) < SLIDE_DURATION
    }
}

#[derive(Default)]
pub struct SlideAnimator {
    slides: HashMap<SharedString, Slide>,
}

impl SlideAnimator {
    pub fn offset(
        &mut self,
        key: &SharedString,
        target: Point<Pixels>,
        now: Instant,
    ) -> Point<Pixels> {
        let slide = self
            .slides
            .entry(key.clone())
            .or_insert_with(|| Slide::resting(Point::default(), now));
        if slide.to != target {
            slide.from = slide.value(now);
            slide.to = target;
            slide.started = now;
        }
        slide.value(now)
    }

    pub fn jump(&mut self, key: &SharedString, value: Point<Pixels>, now: Instant) {
        self.slides.insert(key.clone(), Slide::resting(value, now));
    }

    pub fn settle_from(&mut self, key: &SharedString, from: Point<Pixels>, now: Instant) {
        self.slides.insert(
            key.clone(),
            Slide {
                from,
                to: Point::default(),
                started: now,
            },
        );
    }

    pub fn current(&self, key: &SharedString, now: Instant) -> Point<Pixels> {
        self.slides
            .get(key)
            .map_or(Point::default(), |slide| slide.value(now))
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.slides.values().any(|slide| slide.is_moving(now))
    }

    pub fn clear(&mut self) {
        self.slides.clear();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortableAxis {
    Vertical,
    Free,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DropAnimation {
    SlideIntoPlace,
    SnapWhenMoved,
}

pub struct SortableDrop {
    pub old_index: usize,
    pub new_index: usize,
    keys: Vec<SharedString>,
    drawn: Vec<Point<Pixels>>,
    bounds: Vec<Bounds<Pixels>>,
}

impl SortableDrop {
    pub fn is_move(&self) -> bool {
        self.old_index != self.new_index
    }
}

struct SortableDrag {
    key: SharedString,
    origin: Point<Pixels>,
    current: Point<Pixels>,
    active: bool,
    keyboard_index: Option<usize>,
}

pub struct SortableList {
    drag: Option<SortableDrag>,
    bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    animator: RefCell<SlideAnimator>,
    axis: SortableAxis,
    activation_distance: f32,
}

pub fn closest_index(bounds: &[Bounds<Pixels>], center: Point<Pixels>) -> Option<usize> {
    bounds
        .iter()
        .enumerate()
        .min_by(|(_, first), (_, second)| {
            let distance = |bounds: &Bounds<Pixels>| {
                let delta = bounds.center() - center;
                f32::from(delta.x).hypot(f32::from(delta.y))
            };
            distance(first).total_cmp(&distance(second))
        })
        .map(|(index, _)| index)
}

pub fn shift_offset(
    index: usize,
    old_index: usize,
    new_index: usize,
    bounds: &[Bounds<Pixels>],
) -> Point<Pixels> {
    if old_index < new_index && index > old_index && index <= new_index {
        bounds[index - 1].origin - bounds[index].origin
    } else if new_index < old_index && index >= new_index && index < old_index {
        bounds[index + 1].origin - bounds[index].origin
    } else {
        Point::default()
    }
}

impl SortableList {
    pub fn new(axis: SortableAxis, activation_distance: f32) -> Self {
        Self {
            drag: None,
            bounds: Rc::default(),
            animator: RefCell::default(),
            axis,
            activation_distance,
        }
    }

    pub fn begin(&mut self, key: SharedString, position: Point<Pixels>) {
        self.drag = Some(SortableDrag {
            key,
            origin: position,
            current: position,
            active: false,
            keyboard_index: None,
        });
    }

    pub fn begin_keyboard(&mut self, key: SharedString, keys: &[SharedString]) {
        let index = keys.iter().position(|candidate| candidate == &key);
        if self.bounds.borrow().len() != keys.len() || index.is_none() {
            return;
        }
        self.drag = Some(SortableDrag {
            key,
            origin: Point::default(),
            current: Point::default(),
            active: true,
            keyboard_index: index,
        });
    }

    pub fn step_keyboard(&mut self, forward: bool, keys: &[SharedString]) {
        let bounds = self.bounds.borrow();
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let (Some(index), Some(old_index)) = (
            drag.keyboard_index,
            keys.iter().position(|key| key == &drag.key),
        ) else {
            return;
        };
        let next = if forward {
            index + 1
        } else {
            index.saturating_sub(1)
        };
        let (Some(target), Some(start)) = (bounds.get(next), bounds.get(old_index)) else {
            return;
        };
        drag.keyboard_index = Some(next);
        drag.current = target.origin - start.origin;
    }

    pub fn is_keyboard_dragging(&self) -> bool {
        self.drag
            .as_ref()
            .is_some_and(|drag| drag.keyboard_index.is_some())
    }

    pub fn cancel(&mut self) {
        self.drag = None;
    }

    pub fn move_to(&mut self, position: Point<Pixels>) {
        let activation_distance = self.activation_distance;
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.current = position;
        let distance = drag.current - drag.origin;
        if f32::from(distance.x).hypot(f32::from(distance.y)) >= activation_distance {
            drag.active = true;
        }
    }

    pub fn is_capturing(&self) -> bool {
        self.drag.is_some()
    }

    pub fn dragging_key(&self) -> Option<&SharedString> {
        self.drag
            .as_ref()
            .filter(|drag| drag.active)
            .map(|drag| &drag.key)
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.animator.borrow().is_animating(now)
    }

    fn delta(&self) -> Point<Pixels> {
        let Some(drag) = self.drag.as_ref() else {
            return Point::default();
        };
        let delta = drag.current - drag.origin;
        match self.axis {
            SortableAxis::Vertical => Point {
                x: px(0.0),
                y: delta.y,
            },
            SortableAxis::Free => delta,
        }
    }

    pub fn target(&self, keys: &[SharedString]) -> Option<(usize, usize)> {
        let drag = self.drag.as_ref().filter(|drag| drag.active)?;
        let bounds = self.bounds.borrow();
        if bounds.len() != keys.len() {
            return None;
        }
        let old_index = keys.iter().position(|key| key == &drag.key)?;
        let new_index = closest_index(&bounds, bounds[old_index].center() + self.delta())?;
        Some((old_index, new_index))
    }

    pub fn offsets(&self, keys: &[SharedString], now: Instant) -> Vec<Point<Pixels>> {
        let target = self.target(keys);
        let delta = self.delta();
        let by_keyboard = self.is_keyboard_dragging();
        let bounds = self.bounds.borrow().clone();
        let mut animator = self.animator.borrow_mut();
        keys.iter()
            .enumerate()
            .map(|(index, key)| match target {
                Some((old_index, _)) if index == old_index && by_keyboard => {
                    animator.offset(key, delta, now)
                }
                Some((old_index, _)) if index == old_index => {
                    animator.jump(key, delta, now);
                    delta
                }
                Some((old_index, new_index)) => {
                    animator.offset(key, shift_offset(index, old_index, new_index, &bounds), now)
                }
                None => animator.offset(key, Point::default(), now),
            })
            .collect()
    }

    pub fn release(&mut self, keys: &[SharedString], now: Instant) -> Option<SortableDrop> {
        let target = self.target(keys);
        let delta = self.delta();
        self.drag = None;
        let (old_index, new_index) = target?;
        let drawn = keys
            .iter()
            .enumerate()
            .map(|(index, key)| {
                if index == old_index {
                    delta
                } else {
                    self.animator.borrow().current(key, now)
                }
            })
            .collect();
        Some(SortableDrop {
            old_index,
            new_index,
            keys: keys.to_vec(),
            drawn,
            bounds: self.bounds.borrow().clone(),
        })
    }

    pub fn settle(
        &mut self,
        drop: SortableDrop,
        moved: bool,
        animation: DropAnimation,
        now: Instant,
    ) {
        let mut new_keys = drop.keys.clone();
        if moved {
            let item = new_keys.remove(drop.old_index);
            new_keys.insert(drop.new_index, item);
        }
        self.settle_into(drop, &new_keys, animation, now);
    }

    pub fn settle_into(
        &mut self,
        drop: SortableDrop,
        new_keys: &[SharedString],
        animation: DropAnimation,
        now: Instant,
    ) {
        let moved = new_keys != drop.keys.as_slice();
        let mut animator = self.animator.borrow_mut();
        animator.clear();
        if moved && animation == DropAnimation::SnapWhenMoved {
            return;
        }
        let dragged = &drop.keys[drop.old_index];
        let Some(slot) = new_keys.iter().position(|key| key == dragged) else {
            return;
        };
        let (Some(old_bounds), Some(new_bounds)) =
            (drop.bounds.get(drop.old_index), drop.bounds.get(slot))
        else {
            return;
        };
        let from = old_bounds.origin + drop.drawn[drop.old_index] - new_bounds.origin;
        animator.settle_from(dragged, from, now);
    }

    pub fn animation_frames(&self, now: Instant) -> Option<AnyElement> {
        self.is_animating(now).then(|| {
            canvas(
                |_bounds, _window, _cx| {},
                |_bounds, (), window, _cx| window.request_animation_frame(),
            )
            .absolute()
            .size_0()
            .into_any_element()
        })
    }

    pub fn measure(&self, index: usize, count: usize, now: Instant) -> AnyElement {
        let frozen = self.is_capturing() || self.is_animating(now);
        let cell = self.bounds.clone();
        {
            let mut stored = cell.borrow_mut();
            if stored.len() != count {
                stored.resize(count, Bounds::default());
            }
        }
        canvas(
            move |bounds, _window, _cx| {
                if frozen {
                    return;
                }
                if let Some(slot) = cell.borrow_mut().get_mut(index) {
                    *slot = bounds;
                }
            },
            |_bounds, (), _window, _cx| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

pub fn pointer_capture(
    on_move: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    on_up: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |_bounds, (), window, _cx| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    window.clear_text_selection();
                    on_move(event.position, window, cx);
                }
            });
            window.on_mouse_event(move |_event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    on_up(window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn rows() -> Vec<Bounds<Pixels>> {
        (0..4)
            .map(|index| {
                Bounds::new(
                    point(px(0.0), px(index as f32 * 40.0)),
                    size(px(100.0), px(40.0)),
                )
            })
            .collect()
    }

    fn keys() -> Vec<SharedString> {
        ["a", "b", "c", "d"]
            .into_iter()
            .map(SharedString::from)
            .collect()
    }

    fn list_with_rows(axis: SortableAxis) -> SortableList {
        let list = SortableList::new(axis, 8.0);
        *list.bounds.borrow_mut() = rows();
        list
    }

    #[test]
    fn rows_between_make_room_for_the_dragged_row() {
        let bounds = rows();
        assert_eq!(closest_index(&bounds, point(px(50.0), px(95.0))), Some(2));
        assert_eq!(shift_offset(1, 0, 2, &bounds), point(px(0.0), px(-40.0)));
        assert_eq!(shift_offset(2, 0, 2, &bounds), point(px(0.0), px(-40.0)));
        assert_eq!(shift_offset(3, 0, 2, &bounds), Point::default());
        assert_eq!(shift_offset(1, 3, 1, &bounds), point(px(0.0), px(40.0)));
    }

    #[test]
    fn slides_ease_from_where_they_are() {
        let mut animator = SlideAnimator::default();
        let key = SharedString::from("row");
        let start = Instant::now();
        let target = point(px(0.0), px(-40.0));
        assert_eq!(animator.offset(&key, target, start), Point::default());
        assert!(animator.is_animating(start));
        let later = start + Duration::from_millis(125);
        let midway = f32::from(animator.offset(&key, target, later).y);
        assert!(midway < 0.0 && midway > -40.0);
        let done = start + Duration::from_millis(300);
        assert_eq!(animator.offset(&key, target, done), target);
        assert!(!animator.is_animating(done));
    }

    #[test]
    fn drags_only_start_past_the_activation_distance() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        list.begin(SharedString::from("a"), point(px(50.0), px(20.0)));
        list.move_to(point(px(50.0), px(25.0)));
        assert_eq!(list.dragging_key(), None);
        assert_eq!(list.target(&keys()), None);
        list.move_to(point(px(90.0), px(100.0)));
        assert_eq!(list.dragging_key().map(SharedString::as_ref), Some("a"));
        assert_eq!(list.target(&keys()), Some((0, 2)));
    }

    #[test]
    fn the_dragged_row_follows_the_pointer_on_its_axis() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        let now = Instant::now();
        list.begin(SharedString::from("a"), point(px(50.0), px(20.0)));
        list.move_to(point(px(90.0), px(100.0)));
        let offsets = list.offsets(&keys(), now);
        assert_eq!(offsets[0], point(px(0.0), px(80.0)));
        assert_eq!(offsets[1], Point::default());
        assert!(list.is_animating(now));
    }

    #[test]
    fn arrow_keys_move_the_row_one_slot_at_a_time() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        let now = Instant::now();
        list.begin_keyboard(SharedString::from("b"), &keys());
        assert!(list.is_keyboard_dragging());
        list.step_keyboard(true, &keys());
        list.step_keyboard(true, &keys());
        assert_eq!(list.target(&keys()), Some((1, 3)));
        list.step_keyboard(true, &keys());
        assert_eq!(list.target(&keys()), Some((1, 3)));
        list.step_keyboard(false, &keys());
        let drop = list.release(&keys(), now).expect("dropped on a row");
        assert_eq!((drop.old_index, drop.new_index), (1, 2));
        list.begin_keyboard(SharedString::from("a"), &keys());
        list.cancel();
        assert!(!list.is_capturing());
    }

    #[test]
    fn a_moved_drop_slides_the_row_into_its_new_slot() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        let dragging = Instant::now();
        list.begin(SharedString::from("a"), point(px(50.0), px(20.0)));
        list.move_to(point(px(50.0), px(95.0)));
        list.offsets(&keys(), dragging);
        let start = dragging + Duration::from_millis(300);
        list.offsets(&keys(), start);
        let drop = list.release(&keys(), start).expect("dropped on a row");
        assert_eq!((drop.old_index, drop.new_index), (0, 2));
        list.settle(drop, true, DropAnimation::SlideIntoPlace, start);
        assert!(!list.is_capturing());
        let moved = list
            .animator
            .borrow()
            .current(&SharedString::from("a"), start);
        assert_eq!(moved, point(px(0.0), px(-5.0)));
        let neighbour = list
            .animator
            .borrow()
            .current(&SharedString::from("b"), start);
        assert_eq!(neighbour, Point::default());
        let done = start + Duration::from_millis(300);
        assert!(!list.is_animating(done));
    }

    #[test]
    fn a_group_move_only_slides_the_dragged_row() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        let now = Instant::now();
        list.begin(SharedString::from("a"), point(px(50.0), px(20.0)));
        list.move_to(point(px(50.0), px(140.0)));
        let drop = list.release(&keys(), now).expect("dropped on a row");
        let new_keys: Vec<SharedString> = ["c", "d", "a", "b"]
            .into_iter()
            .map(SharedString::from)
            .collect();
        list.settle_into(drop, &new_keys, DropAnimation::SlideIntoPlace, now);
        let animator = list.animator.borrow();
        assert_eq!(
            animator.current(&SharedString::from("a"), now),
            point(px(0.0), px(40.0))
        );
        assert_eq!(
            animator.current(&SharedString::from("b"), now),
            Point::default()
        );
    }

    #[test]
    fn a_moved_drop_can_snap_instead() {
        let mut list = list_with_rows(SortableAxis::Free);
        let now = Instant::now();
        list.begin(SharedString::from("a"), point(px(50.0), px(20.0)));
        list.move_to(point(px(50.0), px(95.0)));
        list.offsets(&keys(), now);
        let drop = list.release(&keys(), now).expect("dropped on a row");
        list.settle(drop, true, DropAnimation::SnapWhenMoved, now);
        assert!(!list.is_animating(now));
    }

    #[test]
    fn an_unmoved_drop_returns_the_row_to_its_slot() {
        let mut list = list_with_rows(SortableAxis::Vertical);
        let now = Instant::now();
        list.begin(SharedString::from("b"), point(px(50.0), px(60.0)));
        list.move_to(point(px(50.0), px(70.0)));
        let drop = list.release(&keys(), now).expect("dropped on a row");
        assert!(!drop.is_move());
        list.settle(drop, false, DropAnimation::SnapWhenMoved, now);
        assert_eq!(
            list.animator
                .borrow()
                .current(&SharedString::from("b"), now),
            point(px(0.0), px(10.0))
        );
        assert!(list.is_animating(now));
    }
}
