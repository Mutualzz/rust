use gpui::{Context, prelude::*};
use mutualzz_i18n::t;
use mutualzz_protocol::{NotificationPreferencesPatch, PrivacyPreferencesPatch};

use crate::components::onboarding::{OnboardingView, StepContent};
use crate::components::user_settings::pages::app::app_notifications_settings::NotificationsAction;
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyAction, option_labels, option_value,
};
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field, settings_toggle_row,
};

impl OnboardingView {
    pub(crate) fn privacy_step(&mut self, cx: &mut Context<Self>) -> StepContent {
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
        StepContent {
            description: None,
            content: Some(section.into_any_element()),
            can_save: true,
        }
    }
}
