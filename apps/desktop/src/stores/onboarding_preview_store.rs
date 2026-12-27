use gpui::{App, Global};
use mutualzz_client::onboarding_draft::OnboardingDraft;
use mutualzz_client::onboarding_preview::{ActiveOnboardingPreview, OnboardingPreviewState};

#[derive(Default)]
struct OnboardingPreviewGlobal(OnboardingPreviewState);

impl Global for OnboardingPreviewGlobal {}

fn state(cx: &mut App) -> &mut OnboardingPreviewState {
    &mut cx.default_global::<OnboardingPreviewGlobal>().0
}

pub fn start(space_id: &str, draft: OnboardingDraft, cx: &mut App) {
    state(cx).start(space_id, draft);
}

pub fn exit(cx: &mut App) -> Option<String> {
    state(cx).exit()
}

pub fn cancel_unless(space_id: Option<&str>, cx: &mut App) {
    if cx.has_global::<OnboardingPreviewGlobal>() {
        state(cx).cancel_unless(space_id);
    }
}

pub fn preview_for(space_id: &str, cx: &App) -> Option<ActiveOnboardingPreview> {
    cx.try_global::<OnboardingPreviewGlobal>()
        .and_then(|global| global.0.preview_for(space_id).cloned())
}

pub fn take_return_draft(space_id: &str, cx: &mut App) -> Option<OnboardingDraft> {
    state(cx).take_return_draft(space_id)
}
