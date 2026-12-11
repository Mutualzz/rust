use super::*;
use gpui::Pixels;
use std::cell::Cell;
use std::rc::Rc;

const FLIGHT_DURATION: Duration = Duration::from_millis(240);

pub(super) struct ListGlide {
    started_at: Instant,
    start_top: Pixels,
}

pub(super) enum FlightKind {
    Sent {
        origin_top: Pixels,
        rise: Rc<Cell<Option<Pixels>>>,
        text_top: Rc<Cell<Option<Pixels>>>,
    },
    Received,
}

pub(super) struct SendFlight {
    row_key: String,
    started_at: Instant,
    kind: FlightKind,
}

fn flight_ease(progress: f32) -> f32 {
    1.0 - (1.0 - progress).powi(4)
}

fn flight_progress(started_at: Instant) -> f32 {
    (started_at.elapsed().as_secs_f32() / FLIGHT_DURATION.as_secs_f32()).min(1.0)
}

impl MessagePane {
    fn begin_glide(&mut self) {
        if self.list_state.max_offset_for_scrollbar().y <= px(0.0) {
            return;
        }
        if self.list_glide.is_none() && self.list_state.is_following_tail() {
            let viewport_height = self.list_state.viewport_bounds().size.height;
            self.list_state.scroll_by(-viewport_height);
        }
        let start_top = -self.list_state.scroll_px_offset_for_scrollbar().y;
        self.list_glide = Some(ListGlide {
            started_at: Instant::now(),
            start_top,
        });
    }

    pub(super) fn record_send_flight(&mut self, row_key: String, cx: &App) {
        if mutualzz_ui::reduced_motion() {
            return;
        }
        let Some(composer_bounds) = self.composer_input.read(cx).bounds() else {
            return;
        };
        self.begin_glide();
        self.send_flights.push(SendFlight {
            row_key,
            started_at: Instant::now(),
            kind: FlightKind::Sent {
                origin_top: composer_bounds.origin.y,
                rise: Rc::new(Cell::new(None)),
                text_top: Rc::new(Cell::new(None)),
            },
        });
    }

    pub(super) fn record_incoming_flight(&mut self, event: &MessageEvent) {
        let MessageEvent::Created(message) = event else {
            return;
        };
        if message.author_id.is_none() || message.author_id == self.current_user_id {
            return;
        }
        if !self.list_state.is_following_tail() || mutualzz_ui::reduced_motion() {
            return;
        }
        self.begin_glide();
        self.send_flights.push(SendFlight {
            row_key: message.id.clone(),
            started_at: Instant::now(),
            kind: FlightKind::Received,
        });
    }

    pub(super) fn advance_send_flights(&mut self, window: &mut Window) {
        self.send_flights
            .retain(|flight| flight.started_at.elapsed() < FLIGHT_DURATION);
        if !self.send_flights.is_empty() {
            window.request_animation_frame();
        }
        let Some(glide) = &self.list_glide else {
            return;
        };
        let progress = flight_progress(glide.started_at);
        if progress >= 1.0 {
            self.list_glide = None;
            self.list_state.set_follow_mode(FollowMode::Tail);
            return;
        }
        let current_top = -self.list_state.scroll_px_offset_for_scrollbar().y;
        let max_top = self.list_state.max_offset_for_scrollbar().y;
        let target_top = glide.start_top + (max_top - glide.start_top) * flight_ease(progress);
        self.list_state.scroll_by(target_top - current_top);
        window.request_animation_frame();
    }

    pub(super) fn send_flight_index(&self, message: &Message) -> Option<usize> {
        self.send_flights.iter().position(|flight| {
            flight.row_key == message.id || message.nonce.as_deref() == Some(&flight.row_key)
        })
    }

    pub(super) fn send_flight_text_probe(
        &self,
        message: &Message,
    ) -> Option<Rc<Cell<Option<Pixels>>>> {
        let flight = self.send_flights.get(self.send_flight_index(message)?)?;
        match &flight.kind {
            FlightKind::Sent { rise, text_top, .. } if rise.get().is_none() => {
                Some(text_top.clone())
            }
            _ => None,
        }
    }

    pub(super) fn wrap_send_flight(
        &self,
        flight_index: Option<usize>,
        row: AnyElement,
    ) -> AnyElement {
        let Some(flight) = flight_index.and_then(|index| self.send_flights.get(index)) else {
            return row;
        };
        let remaining = 1.0 - flight_ease(flight_progress(flight.started_at));
        match &flight.kind {
            FlightKind::Received => div().opacity(1.0 - remaining).child(row).into_any_element(),
            FlightKind::Sent {
                origin_top,
                rise,
                text_top,
            } => {
                let origin_top = *origin_top;
                let measured_rise = rise.clone();
                let measured_text_top = text_top.clone();
                let offset = rise.get().unwrap_or_default() * remaining;
                let is_measured = rise.get().is_some();
                div()
                    .when(!is_measured, |wrapper| wrapper.opacity(0.0))
                    .on_children_prepainted(move |children_bounds, _window, _cx| {
                        if measured_rise.get().is_none()
                            && let Some(bounds) = children_bounds.first()
                        {
                            let landing_top = measured_text_top.get().unwrap_or(bounds.origin.y);
                            measured_rise.set(Some(origin_top - landing_top));
                        }
                    })
                    .translate(px(0.0), offset)
                    .child(row)
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, FollowMode, ListAlignment, ListState, TestAppContext, Window, div, list,
        prelude::*, px,
    };

    struct GlideList {
        list_state: ListState,
    }

    impl Render for GlideList {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                list(self.list_state.clone(), |_index, _window, _cx| {
                    div().h(px(40.0)).w_full().into_any_element()
                })
                .size_full(),
            )
        }
    }

    #[gpui::test]
    fn freezing_before_a_splice_keeps_the_old_rows_in_place(cx: &mut TestAppContext) {
        let list_state = ListState::new(50, ListAlignment::Bottom, px(600.0));
        list_state.set_follow_mode(FollowMode::Tail);
        let state = list_state.clone();
        let (_view, cx) = cx.add_window_view(|_window, _cx| GlideList { list_state: state });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx);
        let viewport_bottom = list_state.viewport_bounds().bottom();
        list_state.scroll_by(-list_state.viewport_bounds().size.height);
        list_state.splice(50..50, 1);
        draw(cx);
        let last_old_row = list_state.bounds_for_item(49).expect("old row laid out");
        assert_eq!(last_old_row.bottom(), viewport_bottom);
        assert!(!list_state.is_following_tail());

        let start_top = -list_state.scroll_px_offset_for_scrollbar().y;
        let mut previous_new_row_top = None;
        for step in 1..=4 {
            let current_top = -list_state.scroll_px_offset_for_scrollbar().y;
            let max_top = list_state.max_offset_for_scrollbar().y;
            let target_top = start_top + (max_top - start_top) * (step as f32 / 4.0);
            list_state.scroll_by(target_top - current_top);
            draw(cx);
            let new_row_top = list_state.bounds_for_item(50).expect("new row").top();
            if let Some(previous) = previous_new_row_top {
                assert!(new_row_top < previous);
            }
            previous_new_row_top = Some(new_row_top);
        }
        let new_row = list_state.bounds_for_item(50).expect("new row");
        assert_eq!(new_row.bottom(), viewport_bottom);
        assert!(list_state.is_following_tail());
    }
}
