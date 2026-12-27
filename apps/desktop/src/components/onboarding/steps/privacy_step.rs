use std::rc::Rc;

use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{NotificationPreferencesPatch, PrivacyPreferencesPatch, User};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::onboarding::{OnboardingView, StepContent};
use crate::components::profile::popout::{
    PopoutProfile, PopoutProps, ProfilePopoutViewAs, user_profile_popout,
};
use crate::components::profile::popout_composer::PopoutComposer;
use crate::components::user_settings::pages::app::app_notifications_settings::NotificationsAction;
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyAction, option_labels, option_value,
};
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field, settings_toggle_row,
};
use crate::stores::profile_store;

const SETTINGS_MIN_WIDTH: f32 = 320.0;
const PREVIEW_COMPOSER_PRIORITY: usize = 0;
const PREVIEW_VIEWERS: [PreviewViewer; 2] = [PreviewViewer::Stranger, PreviewViewer::Friend];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewViewer {
    #[default]
    Stranger,
    Friend,
}

impl PreviewViewer {
    fn as_str(self) -> &'static str {
        match self {
            PreviewViewer::Stranger => "stranger",
            PreviewViewer::Friend => "friend",
        }
    }

    fn allows(self, audience: &str) -> bool {
        audience == "everyone" || (audience == "friends" && self == PreviewViewer::Friend)
    }
}

impl OnboardingView {
    pub(crate) fn privacy_step(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        let Some(account) = self.account(cx) else {
            return StepContent {
                description: None,
                content: None,
                can_save: true,
            };
        };
        let state = self.client_state.read(cx);
        let privacy = state.privacy_preferences.clone();
        let notifications = state.notification_preferences;
        let labels = option_labels();
        let options: Vec<(&str, &str)> = labels
            .iter()
            .map(|(value, label)| (*value, label.as_str()))
            .collect();
        let dm_chat = self.chat.clone();
        let profile_chat = self.chat.clone();
        let activity_chat = self.chat.clone();
        let recent_chat = self.chat.clone();
        let rows = vec![
            settings_select_field(
                "onboarding-who-can-dm",
                &t("settings:privacy.whoCanDm"),
                Some(&t("settings:privacy.whoCanDmDescription")),
                option_value(&privacy.who_can_dm),
                &options,
                move |value, _window, cx| {
                    let _ = dm_chat.update(cx, |chat, cx| {
                        chat.handle_privacy_action(
                            PrivacyAction::Patch(PrivacyPreferencesPatch {
                                who_can_dm: Some(value.to_string()),
                                ..PrivacyPreferencesPatch::default()
                            }),
                            cx,
                        );
                    });
                },
                cx,
            )
            .into_any_element(),
            settings_select_field(
                "onboarding-profile-visibility",
                &t("settings:privacy.profileVisibility"),
                Some(&t("settings:privacy.profileVisibilityDescription")),
                option_value(&privacy.profile_visibility),
                &options,
                move |value, _window, cx| {
                    let _ = profile_chat.update(cx, |chat, cx| {
                        chat.handle_privacy_action(
                            PrivacyAction::Patch(PrivacyPreferencesPatch {
                                profile_visibility: Some(value.to_string()),
                                ..PrivacyPreferencesPatch::default()
                            }),
                            cx,
                        );
                    });
                },
                cx,
            )
            .into_any_element(),
            settings_toggle_row(
                "onboarding-share-activity",
                &t("settings:notifications.shareActivity"),
                Some(&t("settings:notifications.shareActivityDescription")),
                notifications.share_activity,
                move |checked, _window, cx| {
                    let _ = activity_chat.update(cx, |chat, cx| {
                        chat.handle_notifications_action(
                            NotificationsAction::Patch(NotificationPreferencesPatch {
                                share_activity: Some(checked),
                                ..NotificationPreferencesPatch::default()
                            }),
                            cx,
                        );
                    });
                },
                cx,
            )
            .into_any_element(),
            settings_toggle_row(
                "onboarding-share-recent-activity",
                &t("settings:notifications.shareRecentActivity"),
                Some(&t("settings:notifications.shareRecentActivityDescription")),
                notifications.share_recent_activity,
                move |checked, _window, cx| {
                    let _ = recent_chat.update(cx, |chat, cx| {
                        chat.handle_notifications_action(
                            NotificationsAction::Patch(NotificationPreferencesPatch {
                                share_recent_activity: Some(checked),
                                ..NotificationPreferencesPatch::default()
                            }),
                            cx,
                        );
                    });
                },
                cx,
            )
            .into_any_element(),
        ];
        let section = settings_section("", rows, cx);
        let view_as = ProfilePopoutViewAs {
            profile_hidden: !self.privacy_viewer.allows(&privacy.profile_visibility),
            can_dm: self.privacy_viewer.allows(&privacy.who_can_dm),
            show_activity: notifications.share_activity,
            show_recent_activity: notifications.share_recent_activity,
        };
        let preview = self.privacy_preview(&account, view_as, window, cx);
        let content = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .flex_basis(px(SETTINGS_MIN_WIDTH))
                    .min_w_0()
                    .child(section),
            )
            .child(preview)
            .into_any_element();
        StepContent {
            description: None,
            content: Some(content),
            can_save: true,
        }
    }

    fn privacy_viewer_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let buttons: Vec<AnyElement> = PREVIEW_VIEWERS
            .into_iter()
            .map(|option| {
                Button::new(
                    SharedString::from(format!("onboarding-preview-as-{}", option.as_str())),
                    t(&format!(
                        "settings:onboarding.steps.privacy.viewers.{}",
                        option.as_str()
                    )),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: if option == self.privacy_viewer {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |view, _event, _window, cx| {
                    view.privacy_viewer = option;
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(t("settings:onboarding.steps.privacy.previewAs")),
            )
            .children(buttons)
            .into_any_element()
    }

    fn privacy_preview(
        &mut self,
        account: &User,
        view_as: ProfilePopoutViewAs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        profile_store::resolve_own(&self.rest, cx);
        profile_store::resolve_connections(&account.id, &self.rest, cx);
        profile_store::resolve_recent_activities(&account.id, &self.rest, cx);
        let composer = self.privacy_composer.get_or_insert_with(|| {
            let rest = self.rest.clone();
            let client_state = self.client_state.clone();
            cx.new(|cx| {
                PopoutComposer::new(
                    None,
                    PREVIEW_COMPOSER_PRIORITY,
                    rest,
                    client_state,
                    window,
                    cx,
                )
            })
        });
        let composer = composer.clone();
        let display_name = account.display_name().to_owned();
        let placeholder = if view_as.can_dm {
            t_args("chat:composer.placeholder.dm", &[("name", &display_name)])
        } else {
            t_args(
                "chat:composer.placeholder.notAccepting",
                &[("name", &display_name)],
            )
        };
        let preview_only = true;
        composer.update(cx, |composer, cx| {
            composer.update_state(placeholder, !view_as.can_dm, preview_only, cx);
        });
        let profile = profile_store::own_profile_or_default(&account.id, cx);
        let store = profile_store::read(cx);
        let connections = store.connections(&account.id);
        let recent = store.recent_activities(&account.id);
        let summary = crate::components::presence::summarize(None, false, &self.rest, cx);
        let scoped_theme = profile
            .theme
            .as_ref()
            .filter(|_| !view_as.profile_hidden)
            .and_then(crate::contexts::profile_theme::build_profile_theme);
        let props = PopoutProps {
            on_edit_part: None,
            view_as: Some(view_as),
            cosmetic_overrides: Default::default(),
            member_cosmetics: None,
            user: account,
            display_name,
            profile: PopoutProfile::Loaded(Box::new(profile)),
            connections,
            recent,
            recent_expanded: false,
            on_toggle_recent: Rc::new(|_window, _cx| {}),
            opened_at: self.opened_at,
            summary,
            is_self: true,
            composer: Some(composer),
            expanded: false,
            now_ms: chrono::Utc::now().timestamp_millis(),
            on_toggle_expanded: Rc::new(|_window, _cx| {}),
            on_open_profile_page: None,
            avatar_hash_override: None,
            pronouns_override: None,
            view_switch: None,
            roles: None,
        };
        let toggle = self.privacy_viewer_toggle(cx);
        let rest = self.rest.clone();
        let card = mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let primary_text = cx.theme().typography.colors.primary;
            div()
                .text_color(primary_text)
                .child(user_profile_popout(props, &rest, window, cx))
                .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme_spacing(2.0))
            .child(toggle)
            .child(card)
            .into_any_element()
    }
}
