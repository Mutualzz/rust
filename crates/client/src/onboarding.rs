use mutualzz_protocol::User;

use crate::staff::has_user_flag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Verify,
    Profile,
    Look,
    Spaces,
    Privacy,
}

pub const ONBOARDING_STEPS: [OnboardingStep; 5] = [
    OnboardingStep::Verify,
    OnboardingStep::Profile,
    OnboardingStep::Look,
    OnboardingStep::Spaces,
    OnboardingStep::Privacy,
];

impl OnboardingStep {
    pub fn parse(value: &str) -> Option<Self> {
        ONBOARDING_STEPS
            .into_iter()
            .find(|step| step.as_str() == value)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verify => "verify",
            Self::Profile => "profile",
            Self::Look => "look",
            Self::Spaces => "spaces",
            Self::Privacy => "privacy",
        }
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Self::Verify => "settings:onboarding.steps.verify.title",
            Self::Profile => "settings:onboarding.steps.profile.title",
            Self::Look => "settings:onboarding.steps.look.title",
            Self::Spaces => "settings:onboarding.steps.spaces.title",
            Self::Privacy => "settings:onboarding.steps.privacy.title",
        }
    }
}

pub fn onboarding_steps(user: &User) -> Vec<OnboardingStep> {
    ONBOARDING_STEPS
        .into_iter()
        .filter(|step| *step != OnboardingStep::Verify || !has_user_flag(user, "Verified"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_names_round_trip() {
        for step in ONBOARDING_STEPS {
            assert_eq!(OnboardingStep::parse(step.as_str()), Some(step));
        }
        assert_eq!(OnboardingStep::parse("unknown"), None);
    }
}
