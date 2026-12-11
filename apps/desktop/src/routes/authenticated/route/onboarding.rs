use super::*;

use crate::components::onboarding::profile_nudge::{ProfileNudgeProps, profile_nudge};
use crate::components::onboarding::{OnboardingClosed, OnboardingView};
use mutualzz_client::ProfileFetch;

impl ChatView {
    pub(crate) fn onboarding_visible(&self) -> bool {
        self.onboarding_view.is_some()
    }

    pub(crate) fn needs_onboarding(&self, cx: &App) -> bool {
        self.state.read(cx).needs_onboarding()
    }

    pub(super) fn sync_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let needs_onboarding = self.needs_onboarding(cx);
        match &self.onboarding_view {
            None => {
                if needs_onboarding || self.onboarding_active {
                    self.open_onboarding(!needs_onboarding, window, cx);
                }
            }
            Some((view, _subscription)) => {
                if view.read(cx).is_rerun() {
                    if !self.onboarding_active {
                        self.onboarding_view = None;
                    }
                } else if !needs_onboarding {
                    self.onboarding_view = None;
                    cx.defer_in(window, |chat, window, cx| {
                        chat.finish_onboarding(window, cx);
                    });
                }
            }
        }
    }

    fn open_onboarding(&mut self, is_rerun: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(account) = self.state.read(cx).current_user.clone() else {
            return;
        };
        let rest = self.rest.clone();
        let chat = cx.weak_entity();
        let client_state = self.state.clone();
        let view = cx.new(|cx| {
            OnboardingView::new(rest, chat, client_state, &account, is_rerun, window, cx)
        });
        let subscription = cx.subscribe_in(
            &view,
            window,
            |chat, _view, _event: &OnboardingClosed, window, cx| {
                chat.onboarding_view = None;
                chat.onboarding_active = false;
                chat.navigate_to_resume_route(window, cx);
            },
        );
        self.onboarding_view = Some((view, subscription));
    }

    fn finish_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let invited = cx.global::<AppStore>().onboarding_space_id.clone();
        cx.update_global::<AppStore, _>(|store, _cx| store.set_onboarding_space(None));
        let state = self.state.read(cx);
        let space_id = invited
            .filter(|space_id| state.spaces.iter().any(|space| space.id == *space_id))
            .or_else(|| {
                state
                    .positioned_spaces()
                    .first()
                    .map(|space| space.id.clone())
            });
        let route = match space_id {
            Some(space_id) => AppRoute::SpaceHome(space_id),
            None => AppRoute::Feed(mutualzz_client::navigation::FeedTab::Explore),
        };
        self.navigate(route, window, cx);
        self.nudge_profile_setup(cx);
    }

    fn nudge_profile_setup(&mut self, cx: &mut Context<Self>) {
        let Some(user_id) = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
        else {
            self.check_changelog(cx);
            return;
        };
        self.profile_nudge_pending = true;
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.user_profile(&user_id).await });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.profile_nudge_pending = false;
                match result {
                    Ok(ProfileFetch::Found(profile)) if !profile.configured => {
                        chat.profile_nudge_open = true;
                        cx.notify();
                    }
                    _ => chat.check_changelog(cx),
                }
            });
        })
        .detach();
    }

    fn close_profile_nudge(&mut self, cx: &mut Context<Self>) {
        if !self.profile_nudge_open {
            return;
        }
        self.profile_nudge_open = false;
        cx.notify();
        self.check_changelog(cx);
    }

    pub(super) fn profile_nudge_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.profile_nudge_open {
            return None;
        }
        let close = cx.weak_entity();
        let customize = cx.weak_entity();
        Some(
            profile_nudge(
                ProfileNudgeProps {
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| chat.close_profile_nudge(cx));
                    }),
                    on_customize: Rc::new(move |window, cx| {
                        let _ = customize.update(cx, |chat, cx| {
                            chat.close_profile_nudge(cx);
                            chat.navigate(AppRoute::ProfileEditor(None), window, cx);
                        });
                    }),
                },
                window,
                cx,
            )
            .into_any_element(),
        )
    }

    pub(crate) fn run_onboarding_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.user_settings_open = false;
        self.navigate(AppRoute::Onboarding, window, cx);
    }

    pub(super) fn onboarding_page(&self) -> Option<AnyElement> {
        self.onboarding_view
            .as_ref()
            .map(|(view, _subscription)| view.clone().into_any_element())
    }
}
