use std::rc::Rc;

use gpui::{App, Entity, Window, prelude::*};
use mutualzz_client::{MessagePreferences, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::{Modal, ModalCloseHandler};

use crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio;
use crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved;
use crate::components::cosmetic_creator::cosmetics_field::OpenCosmeticCreator;
use crate::components::settings::SettingsAction;
use crate::components::settings::settings_modal_frame::{
    SettingsModalFrameProps, settings_modal_frame,
};
use crate::components::settings::state::{SettingsState, begin_frame, guarded};
use crate::components::user_settings::ToastHandler;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceHandler, AppearanceValues,
};
use crate::components::user_settings::pages::app::app_connections_settings::DiscordUnlinked;
use crate::components::user_settings::pages::app::app_messages_settings::MessagesHandler;
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsHandler, NotificationsValues,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyHandler, PrivacyValues,
};
use crate::components::user_settings::pages::app::app_voice_video_settings::{
    VoiceVideoHandler, VoiceVideoValues,
};
use crate::components::user_settings::pages::app::app_whats_new_settings::{
    WHATS_NEW_ADDRESS, has_linked_changelog,
};
use crate::components::user_settings::pages::user::discord_import_settings::{
    DiscordImportData, OpenImportedSpace, RunDiscordImport, has_pending_guild,
};
use crate::components::user_settings::pages::user::space_profiles_settings::{
    OpenSpaceProfile, SpaceProfilesData,
};
use crate::components::user_settings::user_settings_categories::{
    USER_SETTINGS_ALIASES, user_settings_categories,
};
use crate::components::user_settings::user_settings_footer::user_settings_footer;
use crate::components::user_settings::user_settings_identity::user_settings_identity;
use crate::components::user_settings::user_settings_page::{
    UserSettingsPageData, user_settings_page,
};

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
    pub voice_video: VoiceVideoValues,
    pub on_voice_video_action: VoiceVideoHandler,
    pub on_toast: ToastHandler,
    pub on_previous_avatar_removed: PreviousAvatarRemoved,
    pub on_open_avatar_studio: OpenAvatarStudio,
    pub on_customize_profile: SettingsAction,
    pub on_open_cosmetic_creator: OpenCosmeticCreator,
    pub on_run_setup: SettingsAction,
    pub on_open_support: SettingsAction,
    pub on_discord_unlinked: DiscordUnlinked,
    pub initial_address: &'static str,
    pub expressions: Vec<mutualzz_protocol::Expression>,
    pub client_state: gpui::Entity<mutualzz_client::ClientState>,
    pub on_open_space_profile: OpenSpaceProfile,
    pub on_run_discord_import: RunDiscordImport,
    pub on_open_imported_space: OpenImportedSpace,
}

const DISCORD_IMPORT_ADDRESS: &str = "connections/discord-import";

fn show_pending_import(state: &Entity<SettingsState>, cx: &mut App) {
    if !has_pending_guild(cx) {
        return;
    }
    let settings = state.read(cx);
    let on_import = settings
        .location()
        .is_some_and(|location| location.address() == DISCORD_IMPORT_ADDRESS);
    if on_import || settings.is_dirty() {
        return;
    }
    state.update(cx, |state, cx| state.go_to(DISCORD_IMPORT_ADDRESS, cx));
}

fn show_linked_changelog(state: &Entity<SettingsState>, cx: &mut App) {
    if !has_linked_changelog(cx) {
        return;
    }
    let settings = state.read(cx);
    let on_whats_new = settings
        .location()
        .is_some_and(|location| location.address() == WHATS_NEW_ADDRESS);
    if on_whats_new || settings.is_dirty() {
        return;
    }
    state.update(cx, |state, cx| state.go_to(WHATS_NEW_ADDRESS, cx));
}

impl RenderOnce for UserSettingsModal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial_address = self.initial_address;
        let state = window.use_keyed_state("user-settings-state", cx, move |_window, cx| {
            SettingsState::new(initial_address, USER_SETTINGS_ALIASES, cx)
        });
        show_pending_import(&state, cx);
        show_linked_changelog(&state, cx);
        let location = begin_frame(&state, user_settings_categories(), window, cx);

        let close_for_log_out = self.on_close.clone();
        let on_log_out = self.on_log_out;
        let log_out: SettingsAction = Rc::new(move |window, cx| {
            close_for_log_out(window, cx);
            on_log_out(window, cx);
        });
        let identity =
            user_settings_identity(self.current_user.as_ref(), &self.rest, &state, window, cx);
        let footer = user_settings_footer(&state, self.on_open_support, log_out.clone(), cx);
        let data = UserSettingsPageData {
            settings: state.clone(),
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
            discord_import: DiscordImportData {
                state: self.client_state.clone(),
                rest: self.rest.clone(),
                run_import: self.on_run_discord_import,
                open_space: Some(self.on_open_imported_space),
            },
            client_state: self.client_state.clone(),
            space_profiles: SpaceProfilesData {
                state: self.client_state,
                rest: self.rest.clone(),
                on_open: self.on_open_space_profile,
            },
            rest: self.rest,
            current_user: self.current_user,
            current_status: self.current_status,
            on_close: self.on_close.clone(),
            on_log_out: log_out,
            on_previous_avatar_removed: self.on_previous_avatar_removed,
            on_open_avatar_studio: self.on_open_avatar_studio,
            on_customize_profile: self.on_customize_profile,
            on_open_cosmetic_creator: self.on_open_cosmetic_creator,
            on_run_setup: self.on_run_setup,
            on_discord_unlinked: self.on_discord_unlinked,
            expressions: self.expressions,
        };
        let sections = location
            .iter()
            .flat_map(|location| location.rendered())
            .map(|location| user_settings_page(&location, &data, window, cx))
            .collect();
        let frame = settings_modal_frame(
            SettingsModalFrameProps {
                location,
                identity,
                footer,
                sections,
                on_close: self.on_close.clone(),
            },
            &state,
            window,
            cx,
        );
        Modal::new("user-settings", guarded(&state, self.on_close), frame).show_close_button(false)
    }
}
