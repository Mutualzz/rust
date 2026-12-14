use gpui::{AnyElement, App, Empty, Entity, Window, div, prelude::*};
use mutualzz_client::{MessagePreferences, RestClient};
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_STICKER, Expression, User};
use mutualzz_ui_core::theme_spacing;

use crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio;
use crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved;
use crate::components::cosmetic_creator::cosmetics_field::OpenCosmeticCreator;
use crate::components::settings::SettingsAction;
use crate::components::settings::settings_modal_frame::settings_page_width;
use crate::components::settings::state::SettingsState;
use crate::components::settings::types::SettingsLocation;
use crate::components::user_settings::ToastHandler;
use crate::components::user_settings::pages::app::app_accessibility_settings::app_accessibility_settings;
use crate::components::user_settings::pages::app::app_activity_settings::app_activity_settings;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceHandler, AppearanceProps, AppearanceValues, app_appearance_settings,
};
use crate::components::user_settings::pages::app::app_blocked_users_settings::app_blocked_users_settings;
use crate::components::user_settings::pages::app::app_connections_settings::{
    ConnectionsProps, DiscordUnlinked, app_connections_settings,
};
use crate::components::user_settings::pages::app::app_desktop_settings::app_desktop_settings;
use crate::components::user_settings::pages::app::app_icon_settings::app_icon_settings;
use crate::components::user_settings::pages::app::app_keybinds_settings::app_keybinds_settings;
use crate::components::user_settings::pages::app::app_language_settings::app_language_settings;
use crate::components::user_settings::pages::app::app_layout_settings::app_layout_settings;
use crate::components::user_settings::pages::app::app_messages_settings::{
    MessagesHandler, MessagesProps, MessagesSection, app_messages_settings,
};
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsHandler, NotificationsProps, NotificationsSection, NotificationsValues,
    app_notifications_settings,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyHandler, PrivacyProps, PrivacyValues, app_privacy_settings,
};
use crate::components::user_settings::pages::app::app_registered_games_settings::app_registered_games_settings;
use crate::components::user_settings::pages::app::app_screen_share_settings::app_screen_share_settings;
use crate::components::user_settings::pages::app::app_voice_video_settings::{
    VoiceVideoHandler, VoiceVideoProps, VoiceVideoSection, VoiceVideoValues,
    app_voice_video_settings,
};
use crate::components::user_settings::pages::user::discord_import_settings::{
    DiscordImportData, discord_import_settings,
};
use crate::components::user_settings::pages::user::expressions::user_expressions_settings::{
    ExpressionsProps, user_expressions_settings,
};
use crate::components::user_settings::pages::user::space_profiles_settings::{
    SpaceProfilesData, space_profiles_settings,
};
use crate::components::user_settings::pages::user::user_account_settings::{
    AccountProps, user_account_settings,
};
use crate::components::user_settings::pages::user::user_applications_settings::user_applications_settings;
use crate::components::user_settings::pages::user::user_cosmetics_settings::user_cosmetics_settings;
use crate::components::user_settings::pages::user::user_password_settings::user_password_settings;
use crate::components::user_settings::pages::user::user_profile_page_settings::user_profile_page_settings;
use crate::components::user_settings::pages::user::user_profile_settings::{
    ProfileSettingsProps, user_profile_settings,
};
use crate::components::user_settings::pages::user::user_sessions_settings::user_sessions_settings;

const PAGE_GAP: f32 = 7.5;

pub struct UserSettingsPageData {
    pub settings: Entity<SettingsState>,
    pub appearance: AppearanceValues,
    pub on_appearance_action: AppearanceHandler,
    pub messages: MessagePreferences,
    pub on_messages_action: MessagesHandler,
    pub notifications: NotificationsValues,
    pub on_notifications_action: NotificationsHandler,
    pub privacy: PrivacyValues,
    pub on_privacy_action: PrivacyHandler,
    pub voice_video: VoiceVideoValues,
    pub on_voice_video_action: VoiceVideoHandler,
    pub on_toast: ToastHandler,
    pub rest: RestClient,
    pub current_user: Option<User>,
    pub current_status: String,
    pub on_close: SettingsAction,
    pub on_log_out: SettingsAction,
    pub on_previous_avatar_removed: PreviousAvatarRemoved,
    pub on_open_avatar_studio: OpenAvatarStudio,
    pub on_customize_profile: SettingsAction,
    pub on_open_cosmetic_creator: OpenCosmeticCreator,
    pub on_run_setup: SettingsAction,
    pub on_discord_unlinked: DiscordUnlinked,
    pub expressions: Vec<Expression>,
    pub discord_import: DiscordImportData,
    pub space_profiles: SpaceProfilesData,
    pub client_state: Entity<mutualzz_client::ClientState>,
}

impl UserSettingsPageData {
    fn messages_props(&self, section: MessagesSection) -> MessagesProps {
        MessagesProps {
            section,
            values: self.messages.clone(),
            convert_emoticons: self.privacy.preferences.convert_emoticons,
            rest: self.rest.clone(),
            on_action: self.on_messages_action.clone(),
            on_privacy_action: self.on_privacy_action.clone(),
        }
    }

    fn notifications_props(&self, section: NotificationsSection) -> NotificationsProps {
        NotificationsProps {
            section,
            values: self.notifications.clone(),
            on_action: self.on_notifications_action.clone(),
        }
    }

    fn voice_props(&self, section: VoiceVideoSection) -> VoiceVideoProps {
        VoiceVideoProps {
            section,
            values: self.voice_video.clone(),
            on_action: self.on_voice_video_action.clone(),
        }
    }

    fn appearance_props(&self, window: &Window) -> AppearanceProps {
        AppearanceProps {
            values: self.appearance.clone(),
            content_width: settings_page_width(window),
            on_action: self.on_appearance_action.clone(),
        }
    }

    fn expressions_props(&self, expression_type: u8) -> ExpressionsProps<'_> {
        ExpressionsProps {
            rest: &self.rest,
            expressions: &self.expressions,
            author_id: self.current_user.as_ref().map(|user| user.id.clone()),
            expression_type,
            settings: &self.settings,
        }
    }
}

fn page_column(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(PAGE_GAP))
        .children(children)
        .into_any_element()
}

pub fn user_settings_page(
    location: &SettingsLocation,
    data: &UserSettingsPageData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match location.address().as_str() {
        "profile/avatar" => match data.current_user.clone() {
            Some(account) => user_profile_settings(
                ProfileSettingsProps {
                    account,
                    status: data.current_status.clone(),
                    rest: data.rest.clone(),
                    on_close_settings: data.on_close.clone(),
                    on_previous_removed: data.on_previous_avatar_removed.clone(),
                    on_open_studio: data.on_open_avatar_studio.clone(),
                },
                window,
                cx,
            ),
            None => Empty.into_any_element(),
        },
        "profile/page" => {
            user_profile_page_settings(data.on_close.clone(), data.on_customize_profile.clone(), cx)
        }
        "profile/cosmetics" => user_cosmetics_settings(
            data.client_state.clone(),
            data.rest.clone(),
            data.on_open_cosmetic_creator.clone(),
            cx,
        ),
        "profile/spaces" => space_profiles_settings(data.space_profiles.clone(), cx),
        "expressions/emojis" => {
            user_expressions_settings(data.expressions_props(EXPRESSION_TYPE_EMOJI), window, cx)
        }
        "expressions/stickers" => {
            user_expressions_settings(data.expressions_props(EXPRESSION_TYPE_STICKER), window, cx)
        }
        "account" => match data.current_user.clone() {
            Some(account) => user_account_settings(
                AccountProps {
                    account,
                    rest: data.rest.clone(),
                    settings: data.settings.clone(),
                    on_log_out: data.on_log_out.clone(),
                    on_run_setup: data.on_run_setup.clone(),
                },
                window,
                cx,
            ),
            None => Empty.into_any_element(),
        },
        "security/password" => {
            user_password_settings(&data.rest, data.on_toast.clone(), window, cx)
        }
        "security/sessions" => {
            user_sessions_settings(&data.rest, data.on_toast.clone(), window, cx)
        }
        "privacy/general" => app_privacy_settings(
            PrivacyProps {
                values: data.privacy.clone(),
                dont_show_link_warning: data.appearance.dont_show_link_warning,
                on_action: data.on_privacy_action.clone(),
                on_appearance_action: data.on_appearance_action.clone(),
            },
            window,
            cx,
        ),
        "privacy/activity" => app_activity_settings(
            data.notifications.clone(),
            data.on_notifications_action.clone(),
            window,
            cx,
        ),
        "privacy/blocked" => app_blocked_users_settings(
            &data.privacy.blocked,
            &data.rest,
            data.on_privacy_action.clone(),
            cx,
        ),
        "appearance/theme" => app_appearance_settings(data.appearance_props(window), window, cx),
        "appearance/icons" => {
            app_icon_settings(data.appearance_props(window), &data.settings, window, cx)
        }
        "appearance/layout" => app_layout_settings(data.appearance_props(window), cx),
        "accessibility" => page_column(vec![
            app_accessibility_settings(&data.appearance, &data.on_appearance_action, cx),
            app_language_settings(cx),
        ]),
        "messages/display" => {
            app_messages_settings(data.messages_props(MessagesSection::Display), window, cx)
        }
        "messages/media" => {
            app_messages_settings(data.messages_props(MessagesSection::Media), window, cx)
        }
        "messages/composer" => {
            app_messages_settings(data.messages_props(MessagesSection::Composer), window, cx)
        }
        "notifications/alerts" => {
            app_notifications_settings(data.notifications_props(NotificationsSection::Alerts), cx)
        }
        "notifications/sounds" => {
            app_notifications_settings(data.notifications_props(NotificationsSection::Sounds), cx)
        }
        "voice/voice" => {
            app_voice_video_settings(data.voice_props(VoiceVideoSection::Voice), window, cx)
        }
        "voice/camera" => {
            app_voice_video_settings(data.voice_props(VoiceVideoSection::Camera), window, cx)
        }
        "voice/screen-share" => app_screen_share_settings(cx),
        "connections/accounts" => app_connections_settings(
            ConnectionsProps {
                rest: data.rest.clone(),
                toast: data.on_toast.clone(),
                discord_linked: data.current_user.as_ref().is_some_and(|user| {
                    user.discord_id.as_deref().is_some_and(|id| !id.is_empty())
                }),
                on_discord_unlinked: data.on_discord_unlinked.clone(),
            },
            window,
            cx,
        ),
        "connections/discord-import" => {
            discord_import_settings(data.discord_import.clone(), window, cx)
        }
        "applications" => user_applications_settings(
            &data.rest,
            data.on_toast.clone(),
            &data.settings,
            window,
            cx,
        ),
        "desktop/general" => app_desktop_settings(
            data.notifications.idle_threshold_ms,
            data.on_notifications_action.clone(),
            window,
            cx,
        ),
        "desktop/keybinds" => app_keybinds_settings(cx),
        "games" => app_registered_games_settings(&data.rest, window, cx).into_any_element(),
        "overlay" => crate::components::user_settings::pages::app::app_overlay_settings::app_overlay_settings(cx),
        "whats-new" => crate::components::user_settings::pages::app::app_whats_new_settings::app_whats_new_settings(
            &data.rest,
            &data.client_state,
            window,
            cx,
        ),
        _ => Empty.into_any_element(),
    }
}
