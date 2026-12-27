use std::collections::HashMap;

use crate::onboarding_draft::{OnboardingDraft, to_preview_onboarding};
use crate::space_onboarding::SpaceOnboarding;

#[derive(Debug, Clone)]
pub struct ActiveOnboardingPreview {
    pub space_id: String,
    pub onboarding: SpaceOnboarding,
    pub draft: OnboardingDraft,
    pub generation: u64,
}

#[derive(Debug, Default)]
pub struct OnboardingPreviewState {
    active: Option<ActiveOnboardingPreview>,
    return_drafts: HashMap<String, OnboardingDraft>,
    generation: u64,
}

impl OnboardingPreviewState {
    pub fn start(&mut self, space_id: &str, draft: OnboardingDraft) {
        self.generation += 1;
        self.active = Some(ActiveOnboardingPreview {
            space_id: space_id.to_owned(),
            onboarding: to_preview_onboarding(space_id, &draft),
            draft,
            generation: self.generation,
        });
    }

    pub fn exit(&mut self) -> Option<String> {
        let active = self.active.take()?;
        self.return_drafts
            .insert(active.space_id.clone(), active.draft);
        Some(active.space_id)
    }

    pub fn cancel(&mut self) {
        self.active = None;
    }

    pub fn cancel_unless(&mut self, space_id: Option<&str>) {
        if self
            .active
            .as_ref()
            .is_some_and(|active| Some(active.space_id.as_str()) != space_id)
        {
            self.active = None;
        }
    }

    pub fn preview_for(&self, space_id: &str) -> Option<&ActiveOnboardingPreview> {
        self.active
            .as_ref()
            .filter(|active| active.space_id == space_id)
    }

    pub fn take_return_draft(&mut self, space_id: &str) -> Option<OnboardingDraft> {
        self.return_drafts.remove(space_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exiting_keeps_the_draft_for_the_settings_page() {
        let mut preview = OnboardingPreviewState::default();
        let draft = OnboardingDraft {
            default_channel_ids: vec!["1".into()],
            ..OnboardingDraft::default()
        };
        preview.start("space", draft.clone());
        assert!(preview.preview_for("space").is_some());
        assert!(preview.preview_for("other").is_none());
        assert_eq!(preview.exit().as_deref(), Some("space"));
        assert!(preview.preview_for("space").is_none());
        assert_eq!(preview.take_return_draft("space"), Some(draft));
        assert_eq!(preview.take_return_draft("space"), None);
    }

    #[test]
    fn switching_space_cancels_without_a_return_draft() {
        let mut preview = OnboardingPreviewState::default();
        preview.start("space", OnboardingDraft::default());
        preview.cancel_unless(Some("space"));
        assert!(preview.preview_for("space").is_some());
        preview.cancel_unless(Some("other"));
        assert!(preview.preview_for("space").is_none());
        assert_eq!(preview.take_return_draft("space"), None);
    }
}
