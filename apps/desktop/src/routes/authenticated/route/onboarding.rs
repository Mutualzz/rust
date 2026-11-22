use super::*;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, Variant, theme_spacing};

const TEXT_MAX_WIDTH: f32 = 480.0;
const BUTTONS_MAX_WIDTH: f32 = 360.0;

impl ChatView {
    pub(super) fn needs_onboarding(&self, cx: &App) -> bool {
        if cx.global::<AppStore>().onboarding_completed {
            return false;
        }
        let state = self.state.read(cx);
        state.current_user.is_some() && state.spaces.is_empty() && state.friends().is_empty()
    }

    fn finish_onboarding(
        &mut self,
        next: OnboardingTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.update_global::<AppStore, _>(|store, _cx| store.set_onboarding_completed());
        match next {
            OnboardingTarget::Profile => self.navigate(AppRoute::ProfileEditor, window, cx),
            OnboardingTarget::Feed => self.navigate(
                AppRoute::Feed(mutualzz_client::navigation::FeedTab::Explore),
                window,
                cx,
            ),
            OnboardingTarget::Spaces => self.navigate_to_mode(ModeKey::Spaces, window, cx),
        }
    }

    pub(super) fn onboarding_page(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.onboarding_active {
            return None;
        }
        let muted = cx.theme().typography.colors.muted;
        let button =
            |id: &'static str,
             label: &str,
             variant: Variant,
             next: OnboardingTarget,
             cx: &mut Context<Self>| {
                Button::new(
                    id,
                    label,
                    ButtonProps {
                        variant,
                        full_width: true,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(move |chat, _event, window, cx| {
                    chat.finish_onboarding(next, window, cx)
                }))
            };
        Some(
            div()
                .flex()
                .flex_col()
                .size_full()
                .items_center()
                .justify_center()
                .gap(theme_spacing(3.0))
                .px(theme_spacing(3.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.5))
                        .w_full()
                        .max_w(px(TEXT_MAX_WIDTH))
                        .child(
                            div()
                                .typography(TypographyLevel::H4)
                                .text_center()
                                .child(t("settings:onboarding.welcomeTitle")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .text_color(muted)
                                .text_center()
                                .child(t("settings:onboarding.welcomeDescription")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.5))
                        .w_full()
                        .max_w(px(BUTTONS_MAX_WIDTH))
                        .child(button(
                            "onboarding-profile",
                            &t("settings:onboarding.setupProfile"),
                            crate::components::button::default_props().variant,
                            OnboardingTarget::Profile,
                            cx,
                        ))
                        .child(button(
                            "onboarding-feed",
                            &t("settings:onboarding.exploreFeed"),
                            Variant::Soft,
                            OnboardingTarget::Feed,
                            cx,
                        ))
                        .child(button(
                            "onboarding-spaces",
                            &t("settings:onboarding.skipToSpaces"),
                            Variant::Plain,
                            OnboardingTarget::Spaces,
                            cx,
                        )),
                )
                .into_any_element(),
        )
    }
}

#[derive(Clone, Copy)]
enum OnboardingTarget {
    Profile,
    Feed,
    Spaces,
}
