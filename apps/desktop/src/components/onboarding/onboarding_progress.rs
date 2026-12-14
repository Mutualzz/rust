use gpui::{AnyElement, App, FontWeight, div, prelude::*, px, transparent_black};
use mutualzz_client::onboarding::{ONBOARDING_STEPS, OnboardingStep};
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::theme_spacing;

const FONT_SIZE: f32 = 14.0;
const GAP: f32 = 4.0;
const UNDERLINE_WIDTH: f32 = 2.0;
const UNDERLINE_GAP: f32 = 1.0;
const UPCOMING_OPACITY: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressStep {
    Account,
    Step(OnboardingStep),
}

impl ProgressStep {
    fn title_key(self) -> &'static str {
        match self {
            Self::Account => "settings:onboarding.steps.account.title",
            Self::Step(step) => step.title_key(),
        }
    }
}

pub fn account_steps(includes_verify: bool) -> Vec<ProgressStep> {
    std::iter::once(ProgressStep::Account)
        .chain(
            ONBOARDING_STEPS
                .into_iter()
                .filter(|step| includes_verify || *step != OnboardingStep::Verify)
                .map(ProgressStep::Step),
        )
        .collect()
}

pub fn onboarding_progress(steps: &[ProgressStep], current: ProgressStep, cx: &App) -> AnyElement {
    let primary = cx.theme().colors.primary;
    let text = cx.theme().typography.colors.primary;
    let current_index = steps.iter().position(|step| *step == current).unwrap_or(0);
    div()
        .id("onboarding-progress")
        .flex()
        .flex_row()
        .w_full()
        .justify_between()
        .gap(theme_spacing(GAP))
        .overflow_x_scroll()
        .whitespace_nowrap()
        .text_size(px(FONT_SIZE))
        .user_select_none()
        .children(steps.iter().enumerate().map(|(index, step)| {
            let is_current = index == current_index;
            div()
                .flex_none()
                .pb(theme_spacing(UNDERLINE_GAP))
                .border_b(px(UNDERLINE_WIDTH))
                .border_color(if is_current {
                    primary
                } else {
                    transparent_black()
                })
                .font_weight(if is_current {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if index <= current_index {
                    text
                } else {
                    text.opacity(UPCOMING_OPACITY)
                })
                .child(t(step.title_key()))
        }))
        .into_any_element()
}
