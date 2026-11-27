use std::rc::Rc;

use gpui::{App, Window, prelude::*, px};
use mutualzz_client::{MessagePreferences, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::{Modal, ModalCloseHandler, PaperProps};
use mutualzz_ui_core::{OverlaySurfaceRole, SurfaceRole, breakpoint_for_width};

use crate::components::paper::{self, paper};
use crate::components::user_settings::UserSettingsPage;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceHandler, AppearanceValues,
};
use crate::components::user_settings::pages::app::app_messages_settings::MessagesHandler;
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsHandler, NotificationsValues,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyHandler, PrivacyValues,
};
use crate::components::user_settings::user_settings_content::{
    MODAL_RADIUS, SettingsPageData, user_settings_content,
};
use crate::components::user_settings::user_settings_sidebar::{
    SettingsAction, SettingsSidebarProps, user_settings_sidebar,
};

const WIDTH_FRACTION: f32 = 0.75;
const HEIGHT_FRACTION: f32 = 0.825;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 3;

#[derive(IntoElement)]
pub struct UserSettingsModal {
    pub on_close: ModalCloseHandler,
    pub on_log_out: SettingsAction,
    pub current_user: Option<User>,
    pub current_status: String,
    pub rest: RestClient,
    pub appearance: AppearanceValues,
    pub on_appearance_action: AppearanceHandler,
    pub messages: MessagePreferences,
    pub on_messages_action: MessagesHandler,
    pub notifications: NotificationsValues,
    pub on_notifications_action: NotificationsHandler,
    pub privacy: PrivacyValues,
    pub on_privacy_action: PrivacyHandler,
    pub voice_video:
        crate::components::user_settings::pages::app::app_voice_video_settings::VoiceVideoValues,
    pub on_voice_video_action:
        crate::components::user_settings::pages::app::app_voice_video_settings::VoiceVideoHandler,
    pub on_toast: crate::components::user_settings::ToastHandler,
    pub on_previous_avatar_removed:
        crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved,
    pub on_open_avatar_studio:
        crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio,
    pub on_customize_profile: SettingsAction,
    pub on_open_support: SettingsAction,
    pub on_discord_unlinked:
        crate::components::user_settings::pages::app::app_connections_settings::DiscordUnlinked,
    pub initial_page: UserSettingsPage,
    pub expressions: Vec<mutualzz_protocol::Expression>,
    pub client_state: gpui::Entity<mutualzz_client::ClientState>,
    pub on_save_space_profile: crate::components::space::space_profile_editor::SaveSpaceProfile,
    pub on_run_discord_import:
        crate::components::user_settings::pages::user::discord_import_settings::RunDiscordImport,
    pub on_open_imported_space:
        crate::components::user_settings::pages::user::discord_import_settings::OpenImportedSpace,
}

impl RenderOnce for UserSettingsModal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let viewport = window.viewport_size();
        let breakpoint = breakpoint_for_width(f32::from(viewport.width));
        let initial_page = self.initial_page;
        let page_state =
            window.use_keyed_state("user-settings-page", cx, move |_window, _cx| initial_page);
        let page = *page_state.read(cx);
        let content_rest = self.rest.clone();
        let discord_import =
            crate::components::user_settings::pages::user::discord_import_settings::DiscordImportData {
                state: self.client_state.clone(),
                rest: self.rest.clone(),
                run_import: self.on_run_discord_import.clone(),
                open_space: self.on_open_imported_space.clone(),
            };
        let space_profiles =
            crate::components::user_settings::pages::user::space_profiles_settings::SpaceProfilesData {
                state: self.client_state.clone(),
                rest: self.rest.clone(),
                toast: self.on_toast.clone(),
                on_save: self.on_save_space_profile.clone(),
            };
        let on_close = self.on_close.clone();
        let on_log_out = self.on_log_out;
        let close_for_log_out = self.on_close.clone();
        let log_out: SettingsAction = Rc::new(move |window, cx| {
            close_for_log_out(window, cx);
            on_log_out(window, cx);
        });
        let close: SettingsAction = Rc::new(move |window, cx| on_close(window, cx));
        let content_user = self.current_user.clone();
        let content_page_state = page_state.clone();
        let content_log_out = log_out.clone();

        Modal::new(
            "user-settings",
            self.on_close,
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(
                        MODAL_ELEVATION_EMBOSSED,
                        MODAL_ELEVATION,
                    ),
                    surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                    ..paper::default_props()
                },
                cx,
            )
            .w(viewport.width * WIDTH_FRACTION)
            .h(viewport.height * HEIGHT_FRACTION)
            .rounded(px(MODAL_RADIUS.resolve(breakpoint)))
            .overflow_hidden()
            .justify_center()
            .items_center()
            .child(user_settings_sidebar(
                SettingsSidebarProps {
                    current_user: self.current_user,
                    rest: self.rest,
                    page_state,
                    on_open_support: self.on_open_support,
                    on_log_out: log_out,
                },
                cx,
            ))
            .child(user_settings_content(
                page,
                close,
                SettingsPageData {
                    appearance: self.appearance,
                    on_appearance_action: self.on_appearance_action,
                    messages: self.messages,
                    on_messages_action: self.on_messages_action,
                    notifications: self.notifications,
                    on_notifications_action: self.on_notifications_action,
                    privacy: self.privacy,
                    on_privacy_action: self.on_privacy_action,
                    voice_video: self.voice_video,
                    on_voice_video_action: self.on_voice_video_action,
                    on_toast: self.on_toast,
                    rest: content_rest,
                    current_user: content_user,
                    current_status: self.current_status,
                    page_state: content_page_state,
                    on_log_out: content_log_out,
                    on_previous_avatar_removed: self.on_previous_avatar_removed,
                    on_open_avatar_studio: self.on_open_avatar_studio,
                    on_customize_profile: self.on_customize_profile,
                    on_discord_unlinked: self.on_discord_unlinked,
                    expressions: self.expressions,
                    space_profiles,
                    discord_import,
                },
                window,
                cx,
            )),
        )
        .show_close_button(false)
    }
}
