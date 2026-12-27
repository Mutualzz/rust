use mutualzz_client::space_onboarding::{SpaceOnboarding, needs_onboarding, onboarding_query_key};

use super::*;
use crate::components::space_onboarding::space_onboarding_flow::{
    SpaceOnboardingEvent, SpaceOnboardingFlow,
};
use crate::stores::{onboarding_preview_store, query_client, space_guide_queries};
use mutualzz_client::onboarding_preview::ActiveOnboardingPreview;

impl ChatView {
    pub(super) fn space_onboarding_flow(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<SpaceOnboardingFlow>> {
        let Section::Space(space_id) = &self.selected_section else {
            return None;
        };
        let space_id = space_id.clone();
        onboarding_preview_store::cancel_unless(Some(&space_id), cx);
        if let Some(preview) = onboarding_preview_store::preview_for(&space_id, cx) {
            return Some(self.preview_onboarding_flow(&space_id, preview, window, cx));
        }
        self.onboarding_preview_flow = None;
        let pending = self
            .state
            .read(cx)
            .own_space_member(&space_id)
            .is_some_and(|member| needs_onboarding(member.flags));
        if !pending {
            return None;
        }
        let key = onboarding_query_key(&space_id);
        space_guide_queries::ensure_space_onboarding(&self.rest, &space_id, cx);
        let onboarding = query_client::data::<SpaceOnboarding>(&key, cx)
            .filter(|onboarding| onboarding.enabled)
            .cloned()?;
        if let Some((flow, _subscription)) = self.onboarding_flows.get(&space_id) {
            flow.update(cx, |flow, _cx| flow.set_onboarding(&onboarding));
            return Some(flow.clone());
        }
        let rest = self.rest.clone();
        let state = self.state.clone();
        let flow_space_id = space_id.clone();
        let flow = cx
            .new(|cx| SpaceOnboardingFlow::new(rest, state, flow_space_id, onboarding, false, cx));
        let event_space_id = space_id.clone();
        let subscription = cx.subscribe_in(
            &flow,
            window,
            move |chat, _flow, event: &SpaceOnboardingEvent, window, cx| {
                chat.handle_space_onboarding_event(&event_space_id, event, window, cx)
            },
        );
        self.onboarding_flows
            .insert(space_id, (flow.clone(), subscription));
        Some(flow)
    }

    fn preview_onboarding_flow(
        &mut self,
        space_id: &str,
        preview: ActiveOnboardingPreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SpaceOnboardingFlow> {
        if let Some((generation, flow, _subscription)) = &self.onboarding_preview_flow
            && *generation == preview.generation
        {
            return flow.clone();
        }
        let rest = self.rest.clone();
        let state = self.state.clone();
        let flow_space_id = space_id.to_owned();
        let onboarding = preview.onboarding;
        let flow =
            cx.new(|cx| SpaceOnboardingFlow::new(rest, state, flow_space_id, onboarding, true, cx));
        let event_space_id = space_id.to_owned();
        let subscription = cx.subscribe_in(
            &flow,
            window,
            move |chat, _flow, event: &SpaceOnboardingEvent, window, cx| {
                chat.handle_space_onboarding_event(&event_space_id, event, window, cx)
            },
        );
        self.onboarding_preview_flow = Some((preview.generation, flow.clone(), subscription));
        flow
    }

    fn handle_space_onboarding_event(
        &mut self,
        space_id: &str,
        event: &SpaceOnboardingEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SpaceOnboardingEvent::Finished {
                channel_id,
                show_guide,
            } => {
                self.onboarding_flows.remove(space_id);
                if *show_guide {
                    self.navigate(AppRoute::SpaceGuide(space_id.to_owned()), window, cx);
                } else if let Some(channel_id) = channel_id.clone() {
                    self.navigate(
                        AppRoute::SpaceChannel {
                            space_id: space_id.to_owned(),
                            channel_id,
                        },
                        window,
                        cx,
                    );
                }
                cx.notify();
            }
            SpaceOnboardingEvent::ExitPreview => {
                onboarding_preview_store::exit(cx);
                self.onboarding_preview_flow = None;
                self.show_space_settings(
                    space_id.to_owned(),
                    Some("onboarding".to_owned()),
                    window,
                    cx,
                );
                cx.notify();
            }
        }
    }
}
