use super::*;

use crate::components::tour::product_tour::{self, ProductTourProps, TourStop};
use crate::components::tour::product_tour_prompt::{
    MAIN_TOUR_READY_TARGET, MAIN_TOUR_STOPS, MAIN_TOUR_STOPS_KEY,
};
use crate::components::tour::profile_editor_tour::{
    PROFILE_EDITOR_TOUR_READY_TARGET, PROFILE_EDITOR_TOUR_STOPS, PROFILE_EDITOR_TOUR_STOPS_KEY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TourKind {
    Main,
    ProfileEditor,
}

impl TourKind {
    fn stops(self) -> &'static [TourStop] {
        match self {
            TourKind::Main => &MAIN_TOUR_STOPS,
            TourKind::ProfileEditor => &PROFILE_EDITOR_TOUR_STOPS,
        }
    }

    fn stops_key(self) -> &'static str {
        match self {
            TourKind::Main => MAIN_TOUR_STOPS_KEY,
            TourKind::ProfileEditor => PROFILE_EDITOR_TOUR_STOPS_KEY,
        }
    }
}

pub(crate) struct ActiveTour {
    kind: TourKind,
    stops: Vec<TourStop>,
    index: usize,
}

impl ChatView {
    fn main_tour_ready(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        state.current_user.is_some()
            && state.show_tour
            && !state.needs_onboarding()
            && !self.profile_nudge_pending
            && !self.profile_nudge_open
            && product_tour::is_on_screen(MAIN_TOUR_READY_TARGET, cx)
    }

    fn profile_editor_tour_ready(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        state.current_user.is_some()
            && !state.profile_editor_tour_seen
            && self
                .profile_editor
                .as_ref()
                .is_some_and(|editor| editor.read(cx).is_editing())
            && product_tour::is_on_screen(PROFILE_EDITOR_TOUR_READY_TARGET, cx)
    }

    pub(super) fn sync_tour(&mut self, cx: &mut Context<Self>) {
        let wanted = if self.main_tour_ready(cx) {
            Some(TourKind::Main)
        } else if self.profile_editor_tour_ready(cx) {
            Some(TourKind::ProfileEditor)
        } else {
            None
        };
        let Some(kind) = wanted else {
            self.active_tour = None;
            return;
        };
        if let Some(active) = self
            .active_tour
            .as_ref()
            .filter(|active| active.kind == kind)
        {
            let target_lost = active
                .stops
                .get(active.index)
                .is_none_or(|stop| !product_tour::is_on_screen(stop.target, cx));
            if target_lost {
                self.active_tour = None;
            }
            return;
        }
        let stops: Vec<TourStop> = kind
            .stops()
            .iter()
            .copied()
            .filter(|stop| product_tour::is_on_screen(stop.target, cx))
            .collect();
        if stops.is_empty() {
            self.close_tour(kind, cx);
            return;
        }
        self.active_tour = Some(ActiveTour {
            kind,
            stops,
            index: 0,
        });
    }

    fn step_tour(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(active) = self.active_tour.as_mut() else {
            return;
        };
        if forward {
            if active.index + 1 < active.stops.len() {
                active.index += 1;
            }
        } else {
            active.index = active.index.saturating_sub(1);
        }
        cx.notify();
    }

    fn close_tour(&mut self, kind: TourKind, cx: &mut Context<Self>) {
        self.active_tour = None;
        match kind {
            TourKind::Main => {
                let was_shown = self.state.update(cx, |state, _cx| {
                    std::mem::replace(&mut state.show_tour, false)
                });
                if was_shown {
                    let rest = self.rest.clone();
                    Tokio::spawn_result(cx, async move { rest.dismiss_tour().await }).detach();
                    self.check_changelog(cx);
                }
            }
            TourKind::ProfileEditor => {
                self.state
                    .update(cx, |state, _cx| state.profile_editor_tour_seen = true);
                let rest = self.rest.clone();
                let request =
                    Tokio::spawn_result(
                        cx,
                        async move { rest.mark_profile_editor_tour_seen().await },
                    );
                cx.spawn(async move |chat, cx| {
                    if request.await.is_err() {
                        let _ = chat.update(cx, |_chat, cx| {
                            crate::components::toast::show_error(t("settings:syncFailed"), cx);
                        });
                    }
                })
                .detach();
            }
        }
        cx.notify();
    }

    pub(super) fn tour_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let active = self.active_tour.as_ref()?;
        let stop = *active.stops.get(active.index)?;
        let rect = product_tour::target_bounds(stop.target, cx)?;
        let kind = active.kind;
        let close = cx.weak_entity();
        let back = cx.weak_entity();
        let next = cx.weak_entity();
        Some(product_tour::product_tour(
            ProductTourProps {
                stop,
                stops_key: kind.stops_key(),
                rect,
                index: active.index,
                total: active.stops.len(),
                on_close: Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| chat.close_tour(kind, cx));
                }),
                on_back: Rc::new(move |_window, cx| {
                    let _ = back.update(cx, |chat, cx| chat.step_tour(false, cx));
                }),
                on_next: Rc::new(move |_window, cx| {
                    let _ = next.update(cx, |chat, cx| chat.step_tour(true, cx));
                }),
            },
            window,
            cx,
        ))
    }
}
